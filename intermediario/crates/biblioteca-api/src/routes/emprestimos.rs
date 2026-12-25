//! Handlers de empréstimos.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use biblioteca_core::emprestimo::EmprestimoId;
use biblioteca_core::livro::LivroId;
use chrono::Utc;

use crate::auth::Autenticado;
use crate::dto::emprestimo::{EmprestimoFiltrosQuery, EmprestimoRequest, EmprestimoResponse};
use crate::dto::{ApiJson, ApiPath, ApiQuery};
use crate::error::ApiError;
use crate::state::AppState;
use crate::telemetry::request_id;

use super::criado;

/// Rotas do recurso de empréstimos.
pub fn rotas() -> Router<AppState> {
    Router::new()
        .route("/emprestimos", get(listar).post(criar))
        .route("/emprestimos/{id}", get(buscar))
        .route("/emprestimos/{id}/devolucao", post(devolver))
}

async fn criar(
    State(estado): State<AppState>,
    auth: Autenticado,
    cabecalhos: HeaderMap,
    ApiJson(corpo): ApiJson<EmprestimoRequest>,
) -> Result<Response, ApiError> {
    auth.exigir_catalogo()?;
    let novo = corpo.para_dominio(Utc::now())?;
    let correlacao = request_id(&cabecalhos);
    let emprestimo = estado
        .servico
        .criar_emprestimo(&auth.usuario, novo, &correlacao)
        .await?;
    let local = format!("/emprestimos/{}", emprestimo.id.valor());

    criado(local, EmprestimoResponse::from(emprestimo))
}

async fn listar(
    State(estado): State<AppState>,
    _auth: Autenticado,
    ApiQuery(filtros): ApiQuery<EmprestimoFiltrosQuery>,
) -> Result<Json<Vec<EmprestimoResponse>>, ApiError> {
    let status = filtros.status()?;
    let paginacao = filtros.paginacao()?;
    let emprestimos = estado
        .servico
        .listar_emprestimos(status, filtros.livro_id.map(LivroId::novo), paginacao)
        .await?;

    Ok(Json(
        emprestimos
            .into_iter()
            .map(EmprestimoResponse::from)
            .collect(),
    ))
}

async fn buscar(
    State(estado): State<AppState>,
    _auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<EmprestimoResponse>, ApiError> {
    let emprestimo = estado
        .servico
        .buscar_emprestimo(EmprestimoId::novo(id))
        .await?;

    Ok(Json(EmprestimoResponse::from(emprestimo)))
}

async fn devolver(
    State(estado): State<AppState>,
    auth: Autenticado,
    cabecalhos: HeaderMap,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<EmprestimoResponse>, ApiError> {
    auth.exigir_catalogo()?;
    let correlacao = request_id(&cabecalhos);
    let emprestimo = estado
        .servico
        .devolver_emprestimo(&auth.usuario, EmprestimoId::novo(id), &correlacao)
        .await?;

    Ok(Json(EmprestimoResponse::from(emprestimo)))
}
