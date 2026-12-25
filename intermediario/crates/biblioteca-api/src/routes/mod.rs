//! Handlers HTTP organizados por recurso.
//!
//! Nenhum handler tem SQL ou regra de negócio: ele extrai a entrada, converte
//! em tipo de domínio, chama o serviço e monta a resposta.

pub mod auditoria;
pub mod auth;
pub mod autores;
pub mod emprestimos;
pub mod health;
pub mod livros;
pub mod usuarios;

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::error::ApiError;

/// Monta a resposta `201 Created` com o cabeçalho `Location`.
pub(crate) fn criado<T: Serialize>(local: String, corpo: T) -> Result<Response, ApiError> {
    let local = HeaderValue::from_str(&local).map_err(ApiError::interno)?;
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, local)],
        Json(corpo),
    )
        .into_response())
}
