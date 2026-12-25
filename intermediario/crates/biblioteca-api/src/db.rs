//! Pool de conexões Postgres e aplicação das migrations.

use std::str::FromStr;
use std::time::Duration;

use anyhow::{Context, Result};
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use crate::config::Config;

/// Tempo máximo de espera por uma conexão do pool.
const TIMEOUT_AQUISICAO: Duration = Duration::from_secs(5);

/// Abre o pool da aplicação e aplica as migrations.
///
/// Quando `MIGRATE_DATABASE_URL` é informada, as migrations rodam em um pool
/// auxiliar com o role administrador e são fechadas em seguida; a API usa o
/// pool principal com o role de menor privilégio (`biblioteca_app`).
pub async fn conectar(config: &Config) -> Result<PgPool> {
    let opcoes = PgConnectOptions::from_str(config.database_url())
        .context("DATABASE_URL inválida")?
        .statement_cache_capacity(100)
        .application_name("biblioteca-api");

    let pool = PgPoolOptions::new()
        .max_connections(config.max_conexoes)
        .min_connections(1)
        .acquire_timeout(TIMEOUT_AQUISICAO)
        .idle_timeout(Duration::from_secs(600))
        .test_before_acquire(true)
        .connect_with(opcoes)
        .await
        .context("não foi possível conectar ao Postgres")?;

    match config.migrate_database_url() {
        Some(url_migracao) if url_migracao != config.database_url() => {
            let opcoes_migracao = PgConnectOptions::from_str(url_migracao)
                .context("MIGRATE_DATABASE_URL inválida")?
                .application_name("biblioteca-api-migrate");
            let pool_migracao = PgPoolOptions::new()
                .max_connections(1)
                .acquire_timeout(TIMEOUT_AQUISICAO)
                .connect_with(opcoes_migracao)
                .await
                .context("não foi possível conectar ao Postgres para migrations")?;
            migrar(&pool_migracao).await?;
            pool_migracao.close().await;
        }
        _ => migrar(&pool).await?,
    }

    Ok(pool)
}

/// Aplica as migrations embutidas no binário.
pub async fn migrar(pool: &PgPool) -> Result<()> {
    sqlx::migrate!("./migrations")
        .run(pool)
        .await
        .context("falha ao aplicar as migrations")?;

    Ok(())
}

/// Verifica se o banco responde, usado pelo `/health/ready`.
pub async fn disponivel(pool: &PgPool) -> bool {
    matches!(
        tokio::time::timeout(
            Duration::from_secs(2),
            sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(pool),
        )
        .await,
        Ok(Ok(1))
    )
}
