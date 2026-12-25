//! Handler de autenticação (`POST /auth/login`).

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};

use crate::auth::emitir_token;
use crate::dto::ApiJson;
use crate::dto::auth::{LoginRequest, LoginResponse};
use crate::error::ApiError;
use crate::state::AppState;

/// Rotas públicas de autenticação.
pub fn rotas() -> Router<AppState> {
    Router::new().route("/auth/login", post(login))
}

async fn login(
    State(estado): State<AppState>,
    ApiJson(corpo): ApiJson<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError> {
    let usuario = estado
        .servico
        .autenticar(&corpo.usuario, &corpo.senha)
        .await?;

    let Some((usuario, papel)) = usuario else {
        return Err(ApiError::nao_autenticado(
            "credenciais-invalidas",
            "usuário ou senha inválidos",
        ));
    };

    let token = emitir_token(&estado.config, &usuario, papel)?;
    metrics::counter!("logins_total").increment(1);
    tracing::info!(usuario = %usuario, papel = papel.como_str(), "login realizado");

    Ok(Json(LoginResponse {
        access_token: token,
        token_type: "Bearer",
        expires_in: estado.config.jwt_expiracao_segundos,
    }))
}
