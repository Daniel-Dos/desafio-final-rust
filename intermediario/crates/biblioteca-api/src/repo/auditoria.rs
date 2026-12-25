//! SQL da trilha de auditoria.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection};

use super::ErroRepositorio;

/// Registro persistido na tabela `auditoria`.
#[derive(Debug, Clone, FromRow)]
pub struct RegistroAuditoria {
    /// Identificador do registro.
    pub id: i64,
    /// Quem executou a ação.
    pub ator: String,
    /// Ação executada.
    pub acao: String,
    /// Recurso afetado.
    pub recurso: String,
    /// Resultado da ação.
    pub resultado: String,
    /// Momento do registro.
    pub criado_em: DateTime<Utc>,
}

/// Grava um registro de auditoria.
pub async fn registrar(
    conexao: &mut PgConnection,
    ator: &str,
    acao: &str,
    recurso: &str,
    resultado: &str,
) -> Result<(), ErroRepositorio> {
    sqlx::query("INSERT INTO auditoria (ator, acao, recurso, resultado) VALUES ($1, $2, $3, $4)")
        .bind(ator)
        .bind(acao)
        .bind(recurso)
        .bind(resultado)
        .execute(&mut *conexao)
        .await?;

    Ok(())
}

/// Lista os registros mais recentes primeiro.
pub async fn listar(
    conexao: &mut PgConnection,
    limite: i64,
    offset: i64,
) -> Result<Vec<RegistroAuditoria>, ErroRepositorio> {
    let registros = sqlx::query_as::<_, RegistroAuditoria>(
        "SELECT id, ator, acao, recurso, resultado, criado_em \
         FROM auditoria ORDER BY id DESC LIMIT $1 OFFSET $2",
    )
    .bind(limite)
    .bind(offset)
    .fetch_all(&mut *conexao)
    .await?;

    Ok(registros)
}
