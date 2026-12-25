//! Handlers de autores.

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use biblioteca_core::autor::{AutorId, NovoAutor};

use crate::auth::Autenticado;
use crate::dto::autor::{AutorRequest, AutorResponse};
use crate::dto::paginacao::PaginacaoQuery;
use crate::dto::{ApiJson, ApiPath, ApiQuery};
use crate::error::ApiError;
use crate::state::AppState;

use super::criado;

/// Rotas do recurso de autores.
pub fn rotas() -> Router<AppState> {
    Router::new()
        .route("/autores", get(listar).post(criar))
        .route("/autores/{id}", get(buscar).delete(remover))
}

async fn criar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiJson(corpo): ApiJson<AutorRequest>,
) -> Result<Response, ApiError> {
    auth.exigir_catalogo()?;
    let novo = NovoAutor::novo(&corpo.nome)?;
    let autor = estado.servico.criar_autor(&auth.usuario, novo).await?;
    let local = format!("/autores/{}", autor.id.valor());

    criado(local, AutorResponse::from(autor))
}

async fn listar(
    State(estado): State<AppState>,
    _auth: Autenticado,
    ApiQuery(query): ApiQuery<PaginacaoQuery>,
) -> Result<Json<Vec<AutorResponse>>, ApiError> {
    let paginacao = query.paginacao()?;
    let autores = estado.servico.listar_autores(paginacao).await?;

    Ok(Json(autores.into_iter().map(AutorResponse::from).collect()))
}

async fn buscar(
    State(estado): State<AppState>,
    _auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<AutorResponse>, ApiError> {
    let autor = estado.servico.buscar_autor(AutorId::novo(id)).await?;

    Ok(Json(AutorResponse::from(autor)))
}

async fn remover(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
) -> Result<impl IntoResponse, ApiError> {
    auth.exigir_catalogo()?;
    estado
        .servico
        .remover_autor(&auth.usuario, AutorId::novo(id))
        .await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}
