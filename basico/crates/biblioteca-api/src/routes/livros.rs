//! Handlers de livros.

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use biblioteca_core::autor::AutorId;
use biblioteca_core::livro::LivroId;
use chrono::{Datelike, Utc};

use crate::dto::livro::{LivroFiltrosQuery, LivroRequest, LivroResponse};
use crate::dto::{ApiJson, ApiPath, ApiQuery};
use crate::error::ApiError;
use crate::state::AppState;

use super::criado;

/// Rotas do recurso de livros.
pub fn rotas() -> Router<AppState> {
    Router::new()
        .route("/livros", get(listar).post(criar))
        .route("/livros/{id}", get(buscar).put(atualizar).delete(remover))
}

async fn criar(
    State(estado): State<AppState>,
    ApiJson(corpo): ApiJson<LivroRequest>,
) -> Result<Response, ApiError> {
    let novo = corpo.novo_livro(ano_atual())?;
    let livro = estado.servico.criar_livro(novo).await?;
    let local = format!("/livros/{}", livro.id.valor());

    criado(local, LivroResponse::from(livro))
}

async fn listar(
    State(estado): State<AppState>,
    ApiQuery(filtros): ApiQuery<LivroFiltrosQuery>,
) -> Result<Json<Vec<LivroResponse>>, ApiError> {
    let paginacao = filtros.paginacao()?;
    let livros = estado
        .servico
        .listar_livros(
            filtros.autor_id.map(AutorId::novo),
            filtros.disponivel,
            filtros.q.as_deref(),
            paginacao,
        )
        .await?;

    Ok(Json(livros.into_iter().map(LivroResponse::from).collect()))
}

async fn buscar(
    State(estado): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<LivroResponse>, ApiError> {
    let livro = estado.servico.buscar_livro(LivroId::novo(id)).await?;

    Ok(Json(LivroResponse::from(livro)))
}

async fn atualizar(
    State(estado): State<AppState>,
    ApiPath(id): ApiPath<i64>,
    ApiJson(corpo): ApiJson<LivroRequest>,
) -> Result<Json<LivroResponse>, ApiError> {
    let dados = corpo.atualizar_livro(ano_atual())?;
    let livro = estado
        .servico
        .atualizar_livro(LivroId::novo(id), dados)
        .await?;

    Ok(Json(LivroResponse::from(livro)))
}

async fn remover(
    State(estado): State<AppState>,
    ApiPath(id): ApiPath<i64>,
) -> Result<impl IntoResponse, ApiError> {
    estado.servico.remover_livro(LivroId::novo(id)).await?;

    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// Ano atual usado como limite superior de `ano`.
fn ano_atual() -> i32 {
    Utc::now().year()
}
