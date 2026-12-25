//! Testes dos endpoints de saúde e métricas.

mod common;

use axum::http::StatusCode;

use common::{AppTeste, get};

#[tokio::test]
async fn health_live_responde_200() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/health/live").await;

    assert_eq!(resposta.status, StatusCode::OK);
    assert_eq!(resposta.texto, "ok");
}

#[tokio::test]
async fn health_ready_responde_200_com_banco_disponivel() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/health/ready").await;

    assert_eq!(resposta.status, StatusCode::OK);
    assert_eq!(resposta.texto, "ok");
}

#[tokio::test]
async fn health_ready_devolve_503_com_banco_indisponivel() {
    let app = AppTeste::nova().await;
    app.pool.close().await;

    let resposta = get(&app, "/health/ready").await;

    assert_eq!(resposta.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(resposta.texto, "indisponivel");
}

#[tokio::test]
async fn metrics_expoe_formato_prometheus() {
    let app = AppTeste::nova().await;

    let _ = get(&app, "/health/live").await;
    let resposta = get(&app, "/metrics").await;

    assert_eq!(resposta.status, StatusCode::OK);
    assert!(resposta.content_type().starts_with("text/plain"));
    assert!(resposta.texto.contains("http_requests_total"));
}

#[tokio::test]
async fn respostas_incluem_cabecalhos_de_seguranca_e_request_id() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/health/live").await;

    assert_eq!(resposta.headers["x-content-type-options"], "nosniff");
    assert_eq!(resposta.headers["x-frame-options"], "DENY");
    assert!(resposta.headers.contains_key("x-request-id"));
}
