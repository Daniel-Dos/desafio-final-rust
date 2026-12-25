//! Handlers de livros, incluindo a importação CSV.

use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use biblioteca_core::autor::AutorId;
use biblioteca_core::livro::LivroId;
use chrono::{Datelike, Utc};

use crate::auth::Autenticado;
use crate::dto::livro::{LivroFiltrosQuery, LivroRequest, LivroResponse};
use crate::dto::{ApiJson, ApiPath, ApiQuery};
use crate::error::ApiError;
use crate::state::AppState;

use super::criado;

/// Rotas do recurso de livros.
pub fn rotas() -> Router<AppState> {
    Router::new()
        .route("/livros", get(listar).post(criar))
        .route("/livros/importar", axum::routing::post(importar))
        .route("/livros/{id}", get(buscar).put(atualizar).delete(remover))
}

async fn criar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiJson(corpo): ApiJson<LivroRequest>,
) -> Result<Response, ApiError> {
    auth.exigir_catalogo()?;
    let novo = corpo.novo_livro(ano_atual())?;
    let livro = estado.servico.criar_livro(&auth.usuario, novo).await?;
    let local = format!("/livros/{}", livro.id.valor());

    criado(local, LivroResponse::from(livro))
}

async fn listar(
    State(estado): State<AppState>,
    _auth: Autenticado,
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
    _auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<LivroResponse>, ApiError> {
    let livro = estado.servico.buscar_livro(LivroId::novo(id)).await?;

    Ok(Json(LivroResponse::from(livro)))
}

async fn atualizar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
    ApiJson(corpo): ApiJson<LivroRequest>,
) -> Result<Json<LivroResponse>, ApiError> {
    auth.exigir_catalogo()?;
    let dados = corpo.atualizar_livro(ano_atual())?;
    let livro = estado
        .servico
        .atualizar_livro(&auth.usuario, LivroId::novo(id), dados)
        .await?;

    Ok(Json(LivroResponse::from(livro)))
}

async fn remover(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
) -> Result<impl IntoResponse, ApiError> {
    auth.exigir_catalogo()?;
    estado
        .servico
        .remover_livro(&auth.usuario, LivroId::novo(id))
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

async fn importar(
    State(estado): State<AppState>,
    auth: Autenticado,
    cabecalhos: HeaderMap,
    corpo: Bytes,
) -> Result<Json<crate::dto::importacao::ImportacaoResponse>, ApiError> {
    auth.exigir_catalogo()?;
    let tipo = cabecalhos
        .get(header::CONTENT_TYPE)
        .and_then(|valor| valor.to_str().ok())
        .unwrap_or_default();
    if !tipo.starts_with("text/csv") && !tipo.starts_with("text/plain") {
        return Err(ApiError::midia_nao_suportada("text/csv"));
    }
    let conteudo = std::str::from_utf8(&corpo)
        .map_err(|_| ApiError::requisicao_invalida("CSV deve estar em UTF-8"))?
        .to_owned();
    let relatorio = estado
        .servico
        .importar_livros(&auth.usuario, &conteudo)
        .await?;

    Ok(Json(relatorio))
}

/// Ano atual usado como limite superior de `ano`.
fn ano_atual() -> i32 {
    Utc::now().year()
}
