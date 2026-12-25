//! Montagem do `Router` com rotas, layers e fallback.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use tower_http::request_id::{PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

use crate::error::ApiError;
use crate::routes;
use crate::state::AppState;
use crate::telemetry::{self, CABECALHO_REQUEST_ID, GeradorRequestId};

/// Tamanho máximo aceito no corpo das requisições (1 MiB).
const LIMITE_CORPO: usize = 1024 * 1024;

/// Monta o `Router` completo da aplicação.
pub fn router(estado: AppState) -> Router {
    Router::new()
        .merge(routes::autores::rotas())
        .merge(routes::livros::rotas())
        .merge(routes::emprestimos::rotas())
        .merge(routes::health::rotas())
        .fallback(rota_nao_encontrada)
        .layer(middleware::from_fn(telemetry::registrar_metricas))
        .layer(middleware::from_fn(telemetry::cabecalhos_seguranca))
        .layer(PropagateRequestIdLayer::new(CABECALHO_REQUEST_ID))
        .layer(SetRequestIdLayer::new(
            CABECALHO_REQUEST_ID,
            GeradorRequestId,
        ))
        .layer(DefaultBodyLimit::max(LIMITE_CORPO))
        .layer(TraceLayer::new_for_http())
        .with_state(estado)
}

async fn rota_nao_encontrada() -> ApiError {
    ApiError::rota_nao_encontrada()
}
