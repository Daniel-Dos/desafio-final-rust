//! Testes de integração ponta a ponta da API intermediária.
//!
//! Requerem Postgres e RabbitMQ reais. Sem `TEST_DATABASE_URL`, o teste é
//! ignorado para permitir `cargo test` sem infraestrutura local.
//! Com `TEST_RABBITMQ_URL`, também validam relay do outbox, consumidor
//! idempotente e DLQ.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use biblioteca_api::config::Config;
use biblioteca_api::messaging::{
    self, EXCHANGE, EXCHANGE_DLX, EventoEmprestimo, FILA, FILA_DLQ, ROUTING_FALHA,
    ResultadoProcessamento, TIPO_CRIADO, TIPO_DEVOLVIDO,
};
use biblioteca_api::service::Servico;
use biblioteca_api::{app, db, state::AppState, telemetry};
use lapin::BasicProperties;
use lapin::options::{
    BasicAckOptions, BasicGetOptions, BasicNackOptions, BasicPublishOptions, ConfirmSelectOptions,
};
use lapin::types::FieldTable;
use serde_json::{Value, json};
use tower::ServiceExt;

fn segredo_teste() -> &'static str {
    "segredo-de-teste-com-mais-de-32-bytes"
}

fn config_teste(db_url: &str, migrate_url: Option<String>, rabbit_url: &str) -> Config {
    Config::com_valores(
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
        db_url,
        migrate_url,
        rabbit_url,
        5,
        segredo_teste(),
        "biblioteca-api",
        "biblioteca-web",
        3600,
        Vec::new(),
        Some("admin".to_owned()),
        Some("senha-admin-forte".to_owned()),
        Duration::from_millis(100),
    )
}

struct Resposta {
    status: StatusCode,
    json: Value,
    texto: String,
    location: Option<String>,
}

async fn chamar(
    app: &Router,
    metodo: Method,
    uri: &str,
    token: Option<&str>,
    content_type: Option<&str>,
    corpo: Option<String>,
) -> Resposta {
    let mut construtor = Request::builder().method(metodo).uri(uri);
    if let Some(token) = token {
        construtor = construtor.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(tipo) = content_type {
        construtor = construtor.header(header::CONTENT_TYPE, tipo);
    }
    let requisicao = construtor
        .body(corpo.map(Body::from).unwrap_or_else(Body::empty))
        .expect("requisição válida");

    let resposta = app.clone().oneshot(requisicao).await.expect("resposta");
    let status = resposta.status();
    let location = resposta
        .headers()
        .get(header::LOCATION)
        .and_then(|valor| valor.to_str().ok())
        .map(str::to_owned);
    let bytes = to_bytes(resposta.into_body(), usize::MAX)
        .await
        .expect("corpo lido");
    let texto = String::from_utf8_lossy(&bytes).to_string();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);

    Resposta {
        status,
        json,
        texto,
        location,
    }
}

async fn login(app: &Router, usuario: &str, senha: &str) -> String {
    let resposta = chamar(
        app,
        Method::POST,
        "/auth/login",
        None,
        Some("application/json"),
        Some(serde_json::json!({ "usuario": usuario, "senha": senha }).to_string()),
    )
    .await;
    assert_eq!(
        resposta.status,
        StatusCode::OK,
        "login de {usuario}: {}",
        resposta.texto
    );
    resposta.json["access_token"]
        .as_str()
        .expect("access_token presente")
        .to_owned()
}

fn json_corpo(valor: Value) -> (Option<&'static str>, Option<String>) {
    (Some("application/json"), Some(valor.to_string()))
}

#[tokio::test]
async fn fluxo_completo_seguranca_catalogo_outbox_e_dlq() {
    let Ok(db_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL ausente; teste de integração ignorado");
        return;
    };
    let migrate_url = std::env::var("TEST_MIGRATE_DATABASE_URL")
        .ok()
        .filter(|valor| !valor.is_empty());
    let rabbit_url = std::env::var("TEST_RABBITMQ_URL").unwrap_or_default();
    let tem_broker = !rabbit_url.is_empty();

    let config = Arc::new(config_teste(&db_url, migrate_url.clone(), &rabbit_url));
    let pool = db::conectar(&config)
        .await
        .expect("pool conectado e migrado");

    // Estado limpo e determinístico para o teste. Quando a API roda com a role
    // de menor privilégio, o TRUNCATE usa a role administradora.
    let admin_pool = match migrate_url.as_deref() {
        Some(url) => sqlx::PgPool::connect(url).await.expect("pool admin"),
        None => pool.clone(),
    };
    sqlx::query(
        "TRUNCATE TABLE notificacoes, inbox_evento, outbox_evento, auditoria, \
         emprestimos, livros, autores, usuarios RESTART IDENTITY CASCADE",
    )
    .execute(&admin_pool)
    .await
    .expect("truncate");
    if migrate_url.is_some() {
        admin_pool.close().await;
    }

    let servico = Arc::new(Servico::novo(pool.clone()));
    servico
        .garantir_admin(config.admin_usuario.as_deref(), config.admin_senha())
        .await
        .expect("bootstrap do admin");
    let metricas = telemetry::Metricas::global().expect("métricas");
    let estado = AppState::novo(servico, pool.clone(), metricas, Arc::clone(&config));
    let app = app::router(estado);

    // 1. Rotas públicas e autenticação.
    let vivel = chamar(&app, Method::GET, "/health/live", None, None, None).await;
    assert_eq!(vivel.status, StatusCode::OK);

    let sem_token = chamar(&app, Method::GET, "/autores", None, None, None).await;
    assert_eq!(sem_token.status, StatusCode::UNAUTHORIZED);
    assert!(sem_token.texto.contains("application/problem+json") || !sem_token.json.is_null());

    let login_errado = chamar(
        &app,
        Method::POST,
        "/auth/login",
        None,
        Some("application/json"),
        Some(json!({"usuario": "admin", "senha": "errada"}).to_string()),
    )
    .await;
    assert_eq!(login_errado.status, StatusCode::UNAUTHORIZED);

    let token_admin = login(&app, "admin", "senha-admin-forte").await;

    // Sem Content-Type JSON vira 415.
    let sem_tipo = chamar(
        &app,
        Method::POST,
        "/autores",
        Some(&token_admin),
        None,
        Some(json!({"nome": "Machado"}).to_string()),
    )
    .await;
    assert_eq!(sem_tipo.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // 2. Gestão de usuários e autorização por papel.
    let (ct, body) = json_corpo(json!({
        "usuario": "bia",
        "senha": "senha-bia-forte",
        "papel": "bibliotecario"
    }));
    let criar_bib = chamar(
        &app,
        Method::POST,
        "/usuarios",
        Some(&token_admin),
        ct,
        body,
    )
    .await;
    assert_eq!(criar_bib.status, StatusCode::CREATED, "{}", criar_bib.texto);
    assert_eq!(criar_bib.location.as_deref(), Some("/usuarios/2"));

    let (ct, body) = json_corpo(json!({
        "usuario": "leo",
        "senha": "senha-leo-forte",
        "papel": "leitor"
    }));
    let criar_leitor = chamar(
        &app,
        Method::POST,
        "/usuarios",
        Some(&token_admin),
        ct,
        body,
    )
    .await;
    assert_eq!(
        criar_leitor.status,
        StatusCode::CREATED,
        "{}",
        criar_leitor.texto
    );

    let buscar_usuario = chamar(
        &app,
        Method::GET,
        "/usuarios/2",
        Some(&token_admin),
        None,
        None,
    )
    .await;
    assert_eq!(buscar_usuario.status, StatusCode::OK);
    assert_eq!(buscar_usuario.json["usuario"], "bia");
    assert!(buscar_usuario.json.get("senha_hash").is_none());

    let (ct, body) = json_corpo(json!({
        "usuario": "leo",
        "senha": "outra-senha-forte",
        "papel": "leitor"
    }));
    let duplicado = chamar(
        &app,
        Method::POST,
        "/usuarios",
        Some(&token_admin),
        ct,
        body,
    )
    .await;
    assert_eq!(duplicado.status, StatusCode::CONFLICT);

    let token_bib = login(&app, "bia", "senha-bia-forte").await;
    let token_leitor = login(&app, "leo", "senha-leo-forte").await;

    let (ct, body) = json_corpo(json!({"nome": "Machado de Assis"}));
    let leitor_cria_autor = chamar(
        &app,
        Method::POST,
        "/autores",
        Some(&token_leitor),
        ct,
        body,
    )
    .await;
    assert_eq!(leitor_cria_autor.status, StatusCode::FORBIDDEN);

    let usuarios_leitor = chamar(
        &app,
        Method::GET,
        "/usuarios",
        Some(&token_leitor),
        None,
        None,
    )
    .await;
    assert_eq!(usuarios_leitor.status, StatusCode::FORBIDDEN);

    // 3. CRUD de catálogo e validações.
    let (ct, body) = json_corpo(json!({"nome": "Machado de Assis"}));
    let criar_autor = chamar(&app, Method::POST, "/autores", Some(&token_bib), ct, body).await;
    assert_eq!(
        criar_autor.status,
        StatusCode::CREATED,
        "{}",
        criar_autor.texto
    );
    assert_eq!(criar_autor.location.as_deref(), Some("/autores/1"));

    let (ct, body) = json_corpo(json!({
        "titulo": "Dom Casmurro",
        "isbn": "978-85-359-1066-3",
        "ano": 1899,
        "autorId": 1
    }));
    let criar_livro = chamar(&app, Method::POST, "/livros", Some(&token_bib), ct, body).await;
    assert_eq!(
        criar_livro.status,
        StatusCode::CREATED,
        "{}",
        criar_livro.texto
    );
    assert_eq!(criar_livro.json["isbn"], "9788535910663");
    assert_eq!(criar_livro.json["disponivel"], true);

    let (ct, body) = json_corpo(json!({
        "titulo": "Outro",
        "isbn": "9788535910663",
        "ano": 2000,
        "autorId": 1
    }));
    let isbn_duplicado = chamar(&app, Method::POST, "/livros", Some(&token_bib), ct, body).await;
    assert_eq!(isbn_duplicado.status, StatusCode::CONFLICT);

    let (ct, body) = json_corpo(json!({
        "titulo": "Sem autor",
        "isbn": "9788535910664",
        "ano": 2000,
        "autorId": 999
    }));
    let autor_inexistente = chamar(&app, Method::POST, "/livros", Some(&token_bib), ct, body).await;
    assert_eq!(autor_inexistente.status, StatusCode::UNPROCESSABLE_ENTITY);

    let (ct, body) = json_corpo(json!({"titulo": "Sem autor"}));
    let lixo = chamar(&app, Method::POST, "/livros", Some(&token_bib), ct, body).await;
    assert_eq!(lixo.status, StatusCode::BAD_REQUEST);

    let lista = chamar(
        &app,
        Method::GET,
        "/livros?q=casmurro&disponivel=true",
        Some(&token_leitor),
        None,
        None,
    )
    .await;
    assert_eq!(lista.status, StatusCode::OK);
    assert_eq!(lista.json.as_array().map(Vec::len), Some(1));

    let remover_autor_com_livro = chamar(
        &app,
        Method::DELETE,
        "/autores/1",
        Some(&token_bib),
        None,
        None,
    )
    .await;
    assert_eq!(remover_autor_com_livro.status, StatusCode::CONFLICT);

    // 4. Importação CSV (válidos, inválidos, duplicados no arquivo e no banco).
    let csv = "titulo,isbn,ano,autorId\n\
               Dom Casmurro,978-85-359-1066-3,1899,1\n\
               Quincas Borba,978-85-359-1066-4,1891,1\n\
               Inválido,,1891,1\n\
               Quincas Borba,978-85-359-1066-4,1891,1\n\
               Memórias Póstumas,978-85-359-1066-5,1881,1\n";
    let importar = chamar(
        &app,
        Method::POST,
        "/livros/importar",
        Some(&token_bib),
        Some("text/csv; charset=utf-8"),
        Some(csv.to_owned()),
    )
    .await;
    assert_eq!(importar.status, StatusCode::OK, "{}", importar.texto);
    assert_eq!(importar.json["importados"], 2);
    assert_eq!(importar.json["rejeitados"], 3);

    let tipo_errado = chamar(
        &app,
        Method::POST,
        "/livros/importar",
        Some(&token_bib),
        Some("application/json"),
        Some("{}".to_owned()),
    )
    .await;
    assert_eq!(tipo_errado.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    let cabecalho_errado = chamar(
        &app,
        Method::POST,
        "/livros/importar",
        Some(&token_bib),
        Some("text/csv"),
        Some("a,b\n1,2\n".to_owned()),
    )
    .await;
    assert_eq!(cabecalho_errado.status, StatusCode::BAD_REQUEST);

    // 5. Empréstimo concorrente: apenas um 201 e um 409.
    let previsao = (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339();
    let emissao = |token: &str| {
        let app = app.clone();
        let token = token.to_owned();
        let corpo = json!({
            "livroId": 1,
            "leitor": "Maria",
            "devolucaoPrevista": previsao
        })
        .to_string();
        async move {
            chamar(
                &app,
                Method::POST,
                "/emprestimos",
                Some(&token),
                Some("application/json"),
                Some(corpo),
            )
            .await
        }
    };
    let (r1, r2) = tokio::join!(emissao(&token_bib), emissao(&token_bib));
    let mut statuss = [r1.status, r2.status];
    statuss.sort_by_key(|s| s.as_u16());
    assert_eq!(
        statuss,
        [StatusCode::CREATED, StatusCode::CONFLICT],
        "status inesperados: {:?}",
        statuss
    );
    let emprestimo_id = r1
        .json
        .get("id")
        .or_else(|| r2.json.get("id"))
        .and_then(Value::as_i64)
        .expect("id do empréstimo criado");
    assert_eq!(
        r1.location.clone().or_else(|| r2.location.clone()),
        Some(format!("/emprestimos/{emprestimo_id}"))
    );

    let listar_ativos = chamar(
        &app,
        Method::GET,
        "/emprestimos?status=ativo",
        Some(&token_leitor),
        None,
        None,
    )
    .await;
    assert_eq!(listar_ativos.status, StatusCode::OK);
    assert_eq!(listar_ativos.json.as_array().map(Vec::len), Some(1));

    let remover_livro_com_emprestimo = chamar(
        &app,
        Method::DELETE,
        "/livros/1",
        Some(&token_bib),
        None,
        None,
    )
    .await;
    assert_eq!(remover_livro_com_emprestimo.status, StatusCode::CONFLICT);

    // 6. Outbox: evento gravado na transação do empréstimo.
    let pendentes: (i64, String, String) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE publicado_em IS NULL), \
                (SELECT payload->>'tipo' FROM outbox_evento ORDER BY id LIMIT 1), \
                (SELECT correlation_id FROM outbox_evento ORDER BY id LIMIT 1) \
         FROM outbox_evento",
    )
    .fetch_one(&pool)
    .await
    .expect("consulta outbox");
    assert_eq!(pendentes.0, 1);
    assert_eq!(pendentes.1, TIPO_CRIADO);
    assert!(!pendentes.2.is_empty());

    let evento_criado: EventoEmprestimo = sqlx::query_scalar::<_, Value>(
        "SELECT payload FROM outbox_evento WHERE tipo = $1 ORDER BY id LIMIT 1",
    )
    .bind(TIPO_CRIADO)
    .fetch_one(&pool)
    .await
    .map(|valor| serde_json::from_value(valor).expect("payload válido"))
    .expect("evento de criação no outbox");

    // 7. Consumidor idempotente (inbox + notificação na mesma transação).
    let primeiro = messaging::processar_evento(&pool, &evento_criado)
        .await
        .expect("processa primeira vez");
    assert_eq!(primeiro, ResultadoProcessamento::Processado);
    let segundo = messaging::processar_evento(&pool, &evento_criado)
        .await
        .expect("reprocessa");
    assert_eq!(segundo, ResultadoProcessamento::Duplicado);
    let total_notificacoes: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notificacoes WHERE emprestimo_id = $1")
            .bind(emprestimo_id)
            .fetch_one(&pool)
            .await
            .expect("conta notificações");
    assert_eq!(total_notificacoes, 1);

    // 8. Devolução e regra de empréstimo único.
    let devolver = chamar(
        &app,
        Method::POST,
        &format!("/emprestimos/{emprestimo_id}/devolucao"),
        Some(&token_bib),
        None,
        None,
    )
    .await;
    assert_eq!(devolver.status, StatusCode::OK, "{}", devolver.texto);
    assert_eq!(devolver.json["status"], "devolvido");
    let devolver_de_novo = chamar(
        &app,
        Method::POST,
        &format!("/emprestimos/{emprestimo_id}/devolucao"),
        Some(&token_bib),
        None,
        None,
    )
    .await;
    assert_eq!(devolver_de_novo.status, StatusCode::CONFLICT);

    let livro_disponivel = chamar(
        &app,
        Method::GET,
        "/livros/1",
        Some(&token_leitor),
        None,
        None,
    )
    .await;
    assert_eq!(livro_disponivel.json["disponivel"], true);

    // 9. RabbitMQ: relay com publisher confirm, DLQ e consumo real.
    if tem_broker {
        let conexao = messaging::conectar(&rabbit_url)
            .await
            .expect("conexão RabbitMQ");
        let canal = conexao.create_channel().await.expect("canal");
        messaging::declarar_topologia(&canal)
            .await
            .expect("topologia");
        canal
            .confirm_select(ConfirmSelectOptions::default())
            .await
            .expect("confirm select");
        let _ = canal.queue_purge(FILA.into(), Default::default()).await;
        let _ = canal.queue_purge(FILA_DLQ.into(), Default::default()).await;

        let publicados = messaging::relay_um_ciclo(&pool, &canal)
            .await
            .expect("relay do outbox");
        assert_eq!(publicados, 2);

        let pendentes: i64 =
            sqlx::query_scalar("SELECT count(*) FROM outbox_evento WHERE publicado_em IS NULL")
                .fetch_one(&pool)
                .await
                .expect("conta pendentes");
        assert_eq!(pendentes, 0);

        // Consome os dois eventos publicados e processa de forma idempotente.
        let mut tipos = Vec::new();
        for _ in 0..2 {
            let entrega = canal
                .basic_get(FILA.into(), BasicGetOptions::default())
                .await
                .expect("basic_get")
                .expect("evento na fila");
            let evento: EventoEmprestimo =
                serde_json::from_slice(&entrega.delivery.data).expect("evento JSON");
            let resultado = messaging::processar_evento(&pool, &evento)
                .await
                .expect("processa evento");
            let esperado = if evento.tipo == TIPO_CRIADO {
                // Já processado no passo 7: o inbox garante idempotência.
                ResultadoProcessamento::Duplicado
            } else {
                ResultadoProcessamento::Processado
            };
            assert_eq!(resultado, esperado, "tipo {}", evento.tipo);
            entrega
                .delivery
                .ack(BasicAckOptions::default())
                .await
                .expect("ack");
            tipos.push(evento.tipo);
        }
        tipos.sort();
        let mut esperado = vec![TIPO_CRIADO.to_owned(), TIPO_DEVOLVIDO.to_owned()];
        esperado.sort();
        assert_eq!(tipos, esperado);

        let notificacoes: i64 = sqlx::query_scalar("SELECT count(*) FROM notificacoes")
            .fetch_one(&pool)
            .await
            .expect("conta notificações");
        assert_eq!(notificacoes, 2);

        // Mensagem inválida publicada direto no exchange termina na DLQ.
        canal
            .basic_publish(
                EXCHANGE.into(),
                TIPO_CRIADO.into(),
                BasicPublishOptions::default(),
                b"isto nao e json",
                BasicProperties::default().with_delivery_mode(2),
            )
            .await
            .expect("publish")
            .await
            .expect("confirm");
        let invalida = canal
            .basic_get(FILA.into(), BasicGetOptions::default())
            .await
            .expect("basic_get")
            .expect("mensagem inválida");
        invalida
            .delivery
            .nack(BasicNackOptions {
                multiple: false,
                requeue: false,
            })
            .await
            .expect("nack");
        let morta = canal
            .basic_get(FILA_DLQ.into(), BasicGetOptions::default())
            .await
            .expect("basic_get dlq")
            .expect("mensagem na DLQ");
        assert_eq!(morta.delivery.data, b"isto nao e json");
        assert_eq!(morta.delivery.routing_key.as_str(), ROUTING_FALHA);
        morta
            .delivery
            .ack(BasicAckOptions::default())
            .await
            .expect("ack dlq");

        // Exchange de DLX declarada e fila de DLQ durável existem.
        canal
            .exchange_declare(
                EXCHANGE_DLX.into(),
                lapin::ExchangeKind::Direct,
                lapin::options::ExchangeDeclareOptions {
                    passive: true,
                    ..Default::default()
                },
                FieldTable::default(),
            )
            .await
            .expect("DLX durável");

        let pronto = chamar(&app, Method::GET, "/health/ready", None, None, None).await;
        assert_eq!(pronto.status, StatusCode::OK);

        conexao.close(200, "fim do teste".into()).await.ok();
    }

    // 10. Endpoints administrativos.
    let metricas_leitor = chamar(
        &app,
        Method::GET,
        "/metrics",
        Some(&token_leitor),
        None,
        None,
    )
    .await;
    assert_eq!(metricas_leitor.status, StatusCode::FORBIDDEN);
    let metricas_admin = chamar(
        &app,
        Method::GET,
        "/metrics",
        Some(&token_admin),
        None,
        None,
    )
    .await;
    assert_eq!(metricas_admin.status, StatusCode::OK);
    assert!(metricas_admin.texto.contains("http_requests_total"));
    assert!(metricas_admin.texto.contains("emprestimos_criados_total"));
    assert!(metricas_admin.texto.contains("notificacoes_criadas_total"));

    let auditoria_leitor = chamar(
        &app,
        Method::GET,
        "/auditoria",
        Some(&token_leitor),
        None,
        None,
    )
    .await;
    assert_eq!(auditoria_leitor.status, StatusCode::FORBIDDEN);
    let auditoria = chamar(
        &app,
        Method::GET,
        "/auditoria?limite=100",
        Some(&token_admin),
        None,
        None,
    )
    .await;
    assert_eq!(auditoria.status, StatusCode::OK);
    let registros = auditoria.json.as_array().expect("array de auditoria");
    assert!(
        registros
            .iter()
            .any(|registro| registro["acao"] == "importar")
    );
    assert!(
        registros
            .iter()
            .any(|registro| registro["acao"] == "emprestar")
    );
    assert!(
        registros
            .iter()
            .any(|registro| registro["acao"] == "devolver")
    );

    let rota_inexistente = chamar(
        &app,
        Method::GET,
        "/nao-existe",
        Some(&token_admin),
        None,
        None,
    )
    .await;
    assert_eq!(rota_inexistente.status, StatusCode::NOT_FOUND);
}
