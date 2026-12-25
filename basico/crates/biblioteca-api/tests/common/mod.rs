//! Apoio comum aos testes de integração da API.
//!
//! Cada teste cria um banco SQLite temporário, aplica as migrations e monta o
//! `Router` real da aplicação. As requisições são feitas com
//! `tower::ServiceExt::oneshot`, sem abrir sockets.

#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use biblioteca_api::{app, db, service::Servico, state::AppState, telemetry::Metricas};
use chrono::{Duration as Prazo, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tempfile::TempDir;
use tower::ServiceExt;

/// Aplicação montada sobre um banco temporário.
pub struct AppTeste {
    /// Router completo da aplicação.
    pub router: Router,
    /// Pool usado nas asserções de banco.
    pub pool: SqlitePool,
    /// Diretório temporário mantido vivo enquanto o teste roda.
    _diretorio: TempDir,
}

impl AppTeste {
    /// Cria banco temporário, aplica migrations e monta o router.
    pub async fn nova() -> Self {
        let diretorio = tempfile::tempdir().expect("diretório temporário");
        let caminho = diretorio.path().join("biblioteca.db");

        let opcoes = SqliteConnectOptions::new()
            .filename(&caminho)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(opcoes)
            .await
            .expect("conexão com o banco de teste");

        db::migrar(&pool).await.expect("migrations aplicadas");

        let metricas = Metricas::global().expect("registry de métricas");
        let servico = Arc::new(Servico::novo(pool.clone()));
        let estado = AppState::novo(servico, pool.clone(), metricas);

        Self {
            router: app::router(estado),
            pool,
            _diretorio: diretorio,
        }
    }
}

/// Resposta HTTP devolvida pelos testes.
pub struct Resposta {
    /// Código de status.
    pub status: StatusCode,
    /// Cabeçalhos da resposta.
    pub headers: HeaderMap,
    /// Corpo como texto.
    pub texto: String,
}

impl Resposta {
    /// Interpreta o corpo como JSON.
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.texto).unwrap_or(Value::Null)
    }

    /// Devolve o `Content-Type` da resposta.
    pub fn content_type(&self) -> String {
        self.headers
            .get(header::CONTENT_TYPE)
            .and_then(|valor| valor.to_str().ok())
            .unwrap_or_default()
            .to_owned()
    }
}

/// Envia uma requisição já montada.
async fn enviar(app: &AppTeste, requisicao: Request<Body>) -> Resposta {
    let resposta = app
        .router
        .clone()
        .oneshot(requisicao)
        .await
        .expect("router respondeu");

    let status = resposta.status();
    let headers = resposta.headers().clone();
    let bytes = axum::body::to_bytes(resposta.into_body(), 1024 * 1024)
        .await
        .expect("corpo da resposta");

    Resposta {
        status,
        headers,
        texto: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// Executa um `GET`.
pub async fn get(app: &AppTeste, uri: &str) -> Resposta {
    let requisicao = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .expect("requisição válida");

    enviar(app, requisicao).await
}

/// Executa um `DELETE`.
pub async fn delete(app: &AppTeste, uri: &str) -> Resposta {
    let requisicao = Request::builder()
        .method(Method::DELETE)
        .uri(uri)
        .body(Body::empty())
        .expect("requisição válida");

    enviar(app, requisicao).await
}

/// Executa um `POST` com corpo JSON.
pub async fn post_json(app: &AppTeste, uri: &str, corpo: impl Serialize) -> Resposta {
    let requisicao = requisicao_json(Method::POST, uri, corpo);

    enviar(app, requisicao).await
}

/// Executa um `PUT` com corpo JSON.
pub async fn put_json(app: &AppTeste, uri: &str, corpo: impl Serialize) -> Resposta {
    let requisicao = requisicao_json(Method::PUT, uri, corpo);

    enviar(app, requisicao).await
}

/// Executa um `POST` sem corpo.
pub async fn post_vazio(app: &AppTeste, uri: &str) -> Resposta {
    let requisicao = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .body(Body::empty())
        .expect("requisição válida");

    enviar(app, requisicao).await
}

/// Envia corpo bruto com `Content-Type` opcional, para testar rejeições.
pub async fn post_bruto(
    app: &AppTeste,
    uri: &str,
    content_type: Option<&str>,
    corpo: &str,
) -> Resposta {
    let mut construtor = Request::builder().method(Method::POST).uri(uri);
    if let Some(content_type) = content_type {
        construtor = construtor.header(header::CONTENT_TYPE, content_type);
    }

    let requisicao = construtor
        .body(Body::from(corpo.to_owned()))
        .expect("requisição válida");

    enviar(app, requisicao).await
}

fn requisicao_json(metodo: Method, uri: &str, corpo: impl Serialize) -> Request<Body> {
    let corpo = serde_json::to_string(&corpo).expect("corpo serializável");

    Request::builder()
        .method(metodo)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(corpo))
        .expect("requisição válida")
}

/// Cria um autor e devolve o identificador.
pub async fn criar_autor(app: &AppTeste, nome: &str) -> i64 {
    let resposta = post_json(app, "/autores", json!({ "nome": nome })).await;
    assert_eq!(
        resposta.status,
        StatusCode::CREATED,
        "corpo: {}",
        resposta.texto
    );

    resposta.json()["id"].as_i64().expect("id do autor")
}

/// Cria um livro e devolve o identificador.
pub async fn criar_livro(app: &AppTeste, titulo: &str, isbn: &str, ano: i32, autor_id: i64) -> i64 {
    let resposta = post_json(
        app,
        "/livros",
        json!({ "titulo": titulo, "isbn": isbn, "ano": ano, "autorId": autor_id }),
    )
    .await;
    assert_eq!(
        resposta.status,
        StatusCode::CREATED,
        "corpo: {}",
        resposta.texto
    );

    resposta.json()["id"].as_i64().expect("id do livro")
}

/// Cria um empréstimo com prazo relativo a agora, em dias.
pub async fn criar_emprestimo(app: &AppTeste, livro_id: i64, leitor: &str, dias: i64) -> Resposta {
    let prazo = (Utc::now() + Prazo::days(dias)).to_rfc3339_opts(SecondsFormat::Secs, true);

    post_json(
        app,
        "/emprestimos",
        json!({ "livroId": livro_id, "leitor": leitor, "devolucaoPrevista": prazo }),
    )
    .await
}

/// Monta uma data RFC 3339 deslocada de agora, em dias.
pub fn data_relativa(dias: i64) -> String {
    (Utc::now() + Prazo::days(dias)).to_rfc3339_opts(SecondsFormat::Secs, true)
}
