//! Handlers de saúde e métricas.

use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use crate::auth::Autenticado;
use crate::db;
use crate::messaging;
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
    let banco = db::disponivel(&estado.pool).await;
    let broker = messaging::rabbitmq_disponivel(estado.config.rabbitmq_url()).await;
    if banco && broker {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "indisponivel")
    }
}

async fn metricas(
    State(estado): State<AppState>,
    auth: Autenticado,
) -> Result<Response, StatusCode> {
    auth.exigir_admin().map_err(|_| StatusCode::FORBIDDEN)?;
    let cabecalho = [(
        header::CONTENT_TYPE,
        "text/plain; version=0.0.4; charset=utf-8",
    )];

    Ok((cabecalho, estado.metricas.render()).into_response())
}
