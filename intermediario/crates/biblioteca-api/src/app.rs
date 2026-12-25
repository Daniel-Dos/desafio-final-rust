//! Montagem do `Router` com rotas, layers e fallback.

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

use crate::error::ApiError;
use crate::routes;
use crate::state::AppState;
use crate::telemetry::{self, CABECALHO_REQUEST_ID, GeradorRequestId};

/// Tamanho máximo aceito no corpo das requisições comuns (1 MiB).
const LIMITE_CORPO: usize = 1024 * 1024;
/// Tamanho máximo aceito no CSV de importação (16 MiB).
const LIMITE_IMPORTACAO: usize = 16 * 1024 * 1024;

/// Monta o `Router` completo da aplicação.
pub fn router(estado: AppState) -> Router {
    let cors = if estado.config.cors_origens.is_empty() {
        CorsLayer::new()
    } else {
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(estado.config.cors_origens.clone()))
            .allow_methods([
                axum::http::Method::GET,
                axum::http::Method::POST,
                axum::http::Method::PUT,
                axum::http::Method::DELETE,
            ])
            .allow_headers([
                axum::http::header::AUTHORIZATION,
                axum::http::header::CONTENT_TYPE,
            ])
    };

    Router::new()
        .merge(routes::auth::rotas())
        .merge(routes::autores::rotas())
        .merge(routes::livros::rotas().layer(DefaultBodyLimit::max(LIMITE_IMPORTACAO)))
        .merge(routes::emprestimos::rotas())
        .merge(routes::usuarios::rotas())
        .merge(routes::auditoria::rotas())
        .merge(routes::health::rotas())
        .fallback(rota_nao_encontrada)
        .layer(middleware::from_fn(telemetry::registrar_metricas))
        .layer(middleware::from_fn(telemetry::cabecalhos_seguranca))
        .layer(PropagateRequestIdLayer::new(CABECALHO_REQUEST_ID))
        .layer(SetRequestIdLayer::new(
            CABECALHO_REQUEST_ID,
            GeradorRequestId,
        ))
        .layer(cors)
        .layer(DefaultBodyLimit::max(LIMITE_CORPO))
        .layer(TraceLayer::new_for_http())
        .with_state(estado)
}

async fn rota_nao_encontrada() -> ApiError {
    ApiError::rota_nao_encontrada()
}
