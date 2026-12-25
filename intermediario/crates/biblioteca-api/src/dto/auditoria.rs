//! DTOs de auditoria.

use chrono::{DateTime, Utc};
use serde::Serialize;

/// Registro da trilha de auditoria devolvido por `GET /auditoria`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditoriaResponse {
    /// Identificador do registro.
    pub id: i64,
    /// Quem executou a ação.
    pub ator: String,
    /// Ação executada (criar, atualizar, remover, emprestar, devolver...).
    pub acao: String,
    /// Recurso afetado.
    pub recurso: String,
    /// Resultado da ação.
    pub resultado: String,
    /// Momento do registro.
    pub criado_em: DateTime<Utc>,
}
