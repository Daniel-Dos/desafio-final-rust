//! Testes de integração do recurso de empréstimos.

mod common;

use axum::http::{StatusCode, header};
use serde_json::json;

use common::{
    AppTeste, criar_autor, criar_emprestimo, criar_livro, data_relativa, delete, get, post_json,
    post_vazio,
};

async fn preparar_acervo(app: &AppTeste) -> (i64, i64) {
    let autor = criar_autor(app, "Machado de Assis").await;
    let livro = criar_livro(app, "Dom Casmurro", "9788535910663", 1899, autor).await;

    (autor, livro)
}

#[tokio::test]
async fn cria_emprestimo_e_marca_livro_indisponivel() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;

    let resposta = criar_emprestimo(&app, livro, "Ana", 10).await;

    assert_eq!(resposta.status, StatusCode::CREATED);
    assert_eq!(
        resposta
            .headers
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/emprestimos/1")
    );
    let corpo = resposta.json();
    assert_eq!(corpo["livroId"], livro);
    assert_eq!(corpo["livroTitulo"], "Dom Casmurro");
    assert_eq!(corpo["leitor"], "Ana");
    assert_eq!(corpo["status"], "ativo");
    assert!(corpo["devolvidoEm"].is_null());

    let livro_atualizado = get(&app, &format!("/livros/{livro}")).await;
    assert_eq!(livro_atualizado.json()["disponivel"], false);
}

#[tokio::test]
async fn recusa_segundo_emprestimo_do_mesmo_livro() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;
    let primeiro = criar_emprestimo(&app, livro, "Ana", 10).await;
    assert_eq!(primeiro.status, StatusCode::CREATED);

    let segundo = criar_emprestimo(&app, livro, "Bruno", 10).await;

    assert_eq!(segundo.status, StatusCode::CONFLICT);
    assert_eq!(
        segundo.json()["type"],
        "https://lets-rust.dev/problemas/livro-indisponivel"
    );
}

#[tokio::test]
async fn busca_emprestimo_existente() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;
    let criado = criar_emprestimo(&app, livro, "Ana", 10).await;
    let id = criado.json()["id"].as_i64().expect("id");

    let resposta = get(&app, &format!("/emprestimos/{id}")).await;

    assert_eq!(resposta.status, StatusCode::OK);
    assert_eq!(resposta.json()["id"], id);
}

#[tokio::test]
async fn busca_emprestimo_inexistente_devolve_404() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/emprestimos/999").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lista_emprestimos_por_status_e_livro() {
    let app = AppTeste::nova().await;
    let (autor, livro) = preparar_acervo(&app).await;
    let outro = criar_livro(&app, "Memórias Póstumas", "9788535910664", 1881, autor).await;

    let primeiro = criar_emprestimo(&app, livro, "Ana", 10).await;
    assert_eq!(primeiro.status, StatusCode::CREATED);
    let id = primeiro.json()["id"].as_i64().expect("id");
    let segundo = criar_emprestimo(&app, outro, "Bruno", 10).await;
    assert_eq!(segundo.status, StatusCode::CREATED);

    let devolucao = post_vazio(&app, &format!("/emprestimos/{id}/devolucao")).await;
    assert_eq!(devolucao.status, StatusCode::OK);

    let ativos = get(&app, "/emprestimos?status=ativo").await;
    let corpo = ativos.json();
    assert_eq!(corpo.as_array().map(Vec::len), Some(1));
    assert_eq!(corpo[0]["leitor"], "Bruno");

    let devolvidos = get(&app, "/emprestimos?status=devolvido").await;
    assert_eq!(devolvidos.json().as_array().map(Vec::len), Some(1));

    let por_livro = get(&app, &format!("/emprestimos?livroId={livro}")).await;
    assert_eq!(por_livro.json().as_array().map(Vec::len), Some(1));

    let status_invalido = get(&app, "/emprestimos?status=atrasado").await;
    assert_eq!(status_invalido.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn devolve_emprestimo_e_libera_livro() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;
    let criado = criar_emprestimo(&app, livro, "Ana", 10).await;
    let id = criado.json()["id"].as_i64().expect("id");

    let resposta = post_vazio(&app, &format!("/emprestimos/{id}/devolucao")).await;

    assert_eq!(resposta.status, StatusCode::OK);
    let corpo = resposta.json();
    assert_eq!(corpo["status"], "devolvido");
    assert!(!corpo["devolvidoEm"].is_null());

    let livro_atualizado = get(&app, &format!("/livros/{livro}")).await;
    assert_eq!(livro_atualizado.json()["disponivel"], true);

    let novo = criar_emprestimo(&app, livro, "Bruno", 5).await;
    assert_eq!(novo.status, StatusCode::CREATED);
}

#[tokio::test]
async fn recusa_segunda_devolucao() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;
    let criado = criar_emprestimo(&app, livro, "Ana", 10).await;
    let id = criado.json()["id"].as_i64().expect("id");
    assert_eq!(
        post_vazio(&app, &format!("/emprestimos/{id}/devolucao"))
            .await
            .status,
        StatusCode::OK
    );

    let segunda = post_vazio(&app, &format!("/emprestimos/{id}/devolucao")).await;

    assert_eq!(segunda.status, StatusCode::CONFLICT);
    assert_eq!(
        segunda.json()["type"],
        "https://lets-rust.dev/problemas/emprestimo-ja-devolvido"
    );
}

#[tokio::test]
async fn devolver_emprestimo_inexistente_devolve_404() {
    let app = AppTeste::nova().await;

    let resposta = post_vazio(&app, "/emprestimos/999/devolucao").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn recusa_prazo_no_passado() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;

    let resposta = post_json(
        &app,
        "/emprestimos",
        json!({
            "livroId": livro,
            "leitor": "Ana",
            "devolucaoPrevista": data_relativa(-1),
        }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    let corpo = resposta.json();
    assert_eq!(corpo["errors"][0]["campo"], "devolucaoPrevista");
    assert_eq!(corpo["errors"][0]["mensagem"], "deve estar no futuro");
}

#[tokio::test]
async fn recusa_prazo_acima_de_sessenta_dias() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;

    let resposta = post_json(
        &app,
        "/emprestimos",
        json!({
            "livroId": livro,
            "leitor": "Ana",
            "devolucaoPrevista": data_relativa(61),
        }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        resposta.json()["errors"][0]["mensagem"],
        "deve ser no máximo 60 dias à frente"
    );
}

#[tokio::test]
async fn recusa_livro_inexistente_com_404() {
    let app = AppTeste::nova().await;

    let resposta = post_json(
        &app,
        "/emprestimos",
        json!({
            "livroId": 99,
            "leitor": "Ana",
            "devolucaoPrevista": data_relativa(5),
        }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
    assert_eq!(resposta.json()["detail"], "livro 99 não encontrado");
}

#[tokio::test]
async fn recusa_leitor_vazio() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;

    let resposta = post_json(
        &app,
        "/emprestimos",
        json!({
            "livroId": livro,
            "leitor": " ",
            "devolucaoPrevista": data_relativa(5),
        }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resposta.json()["errors"][0]["campo"], "leitor");
}

#[tokio::test]
async fn emprestimos_simultaneos_resultam_em_um_201_e_um_409() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;
    let prazo = data_relativa(10);
    let corpo = json!({ "livroId": livro, "leitor": "Ana", "devolucaoPrevista": prazo });

    let (primeiro, segundo) = tokio::join!(
        post_json(&app, "/emprestimos", corpo.clone()),
        post_json(&app, "/emprestimos", corpo),
    );

    let mut status = [primeiro.status, segundo.status];
    status.sort_by_key(|codigo| codigo.as_u16());
    assert_eq!(status, [StatusCode::CREATED, StatusCode::CONFLICT]);

    let ativos: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM emprestimos WHERE livro_id = ? AND devolvido_em IS NULL",
    )
    .bind(livro)
    .fetch_one(&app.pool)
    .await
    .expect("consulta de ativos");
    assert_eq!(ativos, 1);
}

#[tokio::test]
async fn remove_livro_emprestado_devolve_409() {
    let app = AppTeste::nova().await;
    let (_, livro) = preparar_acervo(&app).await;
    criar_emprestimo(&app, livro, "Ana", 10).await;

    let resposta = delete(&app, &format!("/livros/{livro}")).await;

    assert_eq!(resposta.status, StatusCode::CONFLICT);
}
