//! Pool de conexões e aplicação das migrations.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use crate::config::Config;

/// Tempo máximo de espera pelo lock de escrita do SQLite.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Abre o pool, configura os PRAGMAs e aplica as migrations.
///
/// O pool é criado com `foreign_keys = ON`, `journal_mode = WAL` e
/// `busy_timeout`, necessários para respeitar as chaves estrangeiras e
/// suportar leituras concorrentes com escritas curtas.
pub async fn conectar(config: &Config) -> Result<SqlitePool> {
    garantir_diretorio(&config.database_url)?;

    let opcoes = SqliteConnectOptions::from_str(&config.database_url)
        .with_context(|| format!("DATABASE_URL inválida: {}", config.database_url))?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(BUSY_TIMEOUT);

    let pool = SqlitePoolOptions::new()
        .max_connections(config.max_conexoes)
        .acquire_timeout(BUSY_TIMEOUT)
        .connect_with(opcoes)
        .await
        .context("não foi possível conectar ao banco de dados")?;

    migrar(&pool).await?;

    Ok(pool)
}

/// Aplica as migrations embutidas no binário.
pub async fn migrar(pool: &SqlitePool) -> Result<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .context("falha ao aplicar as migrations")?;

    Ok(())
}

/// Verifica se o banco responde, usado pelo `/health/ready`.
pub async fn disponivel(pool: &SqlitePool) -> bool {
    sqlx::query("SELECT 1").fetch_one(pool).await.is_ok()
}

/// Cria o diretório do arquivo SQLite quando ele ainda não existe.
fn garantir_diretorio(url: &str) -> Result<()> {
    const PREFIXO: &str = "sqlite://";

    let Some(caminho) = url.strip_prefix(PREFIXO) else {
        return Ok(());
    };
    if caminho.is_empty() || caminho.starts_with(":memory:") {
        return Ok(());
    }

    let caminho = caminho.split('?').next().unwrap_or(caminho);
    if let Some(diretorio) = Path::new(caminho).parent()
        && !diretorio.as_os_str().is_empty()
    {
        std::fs::create_dir_all(diretorio).with_context(|| {
            format!("não foi possível criar o diretório {}", diretorio.display())
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::garantir_diretorio;

    #[test]
    fn ignora_urls_sem_arquivo() {
        assert!(garantir_diretorio("sqlite::memory:").is_ok());
        assert!(garantir_diretorio("postgres://localhost/db").is_ok());
    }
}
