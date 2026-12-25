//! DTOs de entrada e saída da API.
//!
//! Os tipos aqui traduzem JSON (`camelCase`) para os tipos do
//! `biblioteca-core` e vice-versa, mantendo o domínio livre de `serde`.

pub mod auditoria;
pub mod auth;
pub mod autor;
pub mod emprestimo;
pub mod importacao;
pub mod livro;
pub mod paginacao;
pub mod usuario;

use axum::Json;
use axum::extract::{FromRequest, FromRequestParts, Path, Query, Request};
use axum::http::request::Parts;
use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// Extrator JSON que padroniza as rejeições como Problem Details.
///
/// O `Json` do axum devolve 422 para corpo com tipos errados; o contrato pede
/// 400 para JSON malformado e 415 para `Content-Type` errado.
pub struct ApiJson<T>(pub T);

impl<T, S> FromRequest<S> for ApiJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(requisicao: Request, estado: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(requisicao, estado).await {
            Ok(Json(valor)) => Ok(Self(valor)),
            Err(rejeicao) => Err(ApiError::de_rejeicao_json(rejeicao)),
        }
    }
}

/// Extrator de query string que devolve 400 no formato Problem Details.
pub struct ApiQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiQuery<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(partes: &mut Parts, estado: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(partes, estado).await {
            Ok(Query(valor)) => Ok(Self(valor)),
            Err(rejeicao) => Err(ApiError::requisicao_invalida(rejeicao.body_text())),
        }
    }
}

/// Extrator de path que devolve 400 no formato Problem Details.
pub struct ApiPath<T>(pub T);

impl<T, S> FromRequestParts<S> for ApiPath<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(partes: &mut Parts, estado: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(partes, estado).await {
            Ok(Path(valor)) => Ok(Self(valor)),
            Err(rejeicao) => Err(ApiError::requisicao_invalida(rejeicao.body_text())),
        }
    }
}
