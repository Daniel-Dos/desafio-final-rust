//! Handler administrativo da trilha de auditoria.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::auth::Autenticado;
use crate::dto::ApiQuery;
use crate::dto::auditoria::AuditoriaResponse;
use crate::dto::paginacao::PaginacaoQuery;
use crate::error::ApiError;
use crate::state::AppState;

/// Rotas administrativas de auditoria.
pub fn rotas() -> Router<AppState> {
    Router::new().route("/auditoria", get(listar))
}

async fn listar(
    State(estado): State<AppState>,
    auth: Autenticado,
    ApiQuery(query): ApiQuery<PaginacaoQuery>,
) -> Result<Json<Vec<AuditoriaResponse>>, ApiError> {
    auth.exigir_admin()?;
    let paginacao = query.paginacao()?;
    let registros = estado.servico.listar_auditoria(paginacao).await?;

    Ok(Json(
        registros
            .into_iter()
            .map(|registro| AuditoriaResponse {
                id: registro.id,
                ator: registro.ator,
                acao: registro.acao,
                recurso: registro.recurso,
                resultado: registro.resultado,
                criado_em: registro.criado_em,
            })
            .collect(),
    ))
}
