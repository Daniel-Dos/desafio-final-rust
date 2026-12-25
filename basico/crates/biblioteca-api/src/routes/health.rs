//! Handlers de saúde e métricas.

use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::db;
use crate::state::AppState;

/// Rotas de saúde e métricas.
pub fn rotas() -> Router<AppState> {
    Router::new()
        .route("/health/live", get(vivo))
        .route("/health/ready", get(pronto))
        .route("/metrics", get(metricas))
}

async fn vivo() -> &'static str {
    "ok"
}

async fn pronto(State(estado): State<AppState>) -> impl IntoResponse {
    if db::disponivel(&estado.pool).await {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "indisponivel")
    }
}

async fn metricas(State(estado): State<AppState>) -> Response {
    let cabecalho = [(
        header::CONTENT_TYPE,
        "text/plain; version=0.0.4; charset=utf-8",
    )];

    (cabecalho, estado.metricas.render()).into_response()
}
