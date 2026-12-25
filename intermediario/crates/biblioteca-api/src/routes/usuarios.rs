//! Handlers administrativos de usuários.

use axum::extract::State;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use biblioteca_core::usuario::{NovoUsuario, Papel, UsuarioId};

use crate::auth::Autenticado;
use crate::dto::paginacao::PaginacaoQuery;
use crate::dto::usuario::{UsuarioRequest, UsuarioResponse, papel_do_texto};
use crate::dto::{ApiJson, ApiPath, ApiQuery};
use crate::error::ApiError;
use crate::state::AppState;

use super::criado;

/// Rotas administrativas de usuários.
pub fn rotas() -> Router<AppState> {
    Router::new()
        .route("/usuarios", get(listar).post(criar))
        .route("/usuarios/{id}", get(buscar))
}

async fn criar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiJson(corpo): ApiJson<UsuarioRequest>,
) -> Result<Response, ApiError> {
    auth.exigir_admin()?;
    let papel: Papel = papel_do_texto(&corpo.papel)
        .map_err(|erro| ApiError::requisicao_invalida(format!("papel inválido: {erro}")))?;
    let novo = NovoUsuario::novo(&corpo.usuario, &corpo.senha, papel)?;
    let usuario = estado.servico.criar_usuario(&auth.usuario, novo).await?;
    let local = format!("/usuarios/{}", usuario.id.valor());

    criado(local, UsuarioResponse::from(usuario))
}

async fn buscar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiPath(id): ApiPath<i64>,
) -> Result<Json<UsuarioResponse>, ApiError> {
    auth.exigir_admin()?;
    let usuario = estado.servico.buscar_usuario(UsuarioId::novo(id)).await?;

    Ok(Json(UsuarioResponse::from(usuario)))
}

async fn listar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiQuery(query): ApiQuery<PaginacaoQuery>,
) -> Result<Json<Vec<UsuarioResponse>>, ApiError> {
    auth.exigir_admin()?;
    let paginacao = query.paginacao()?;
    let usuarios = estado.servico.listar_usuarios(paginacao).await?;

    Ok(Json(
        usuarios.into_iter().map(UsuarioResponse::from).collect(),
    ))
}
