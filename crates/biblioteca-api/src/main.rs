//! Binário da API: apenas composição das peças da aplicação.

#![forbid(unsafe_code)]

use std::sync::Arc;

use anyhow::Result;
use biblioteca_api::{app, config::Config, db, service::Servico, state::AppState, telemetry};

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::do_ambiente()?;
    telemetry::iniciar(&config)?;

    let pool = db::conectar(&config).await?;
    let metricas = telemetry::Metricas::global()?;

    let servico = Arc::new(Servico::novo(pool.clone()));
    let estado = AppState::novo(servico, pool, metricas);
    let aplicacao = app::router(estado);

    let ouvinte = tokio::net::TcpListener::bind(config.endereco).await?;
    tracing::info!(endereco = %config.endereco, "biblioteca-api iniciada");

    axum::serve(ouvinte, aplicacao)
        .with_graceful_shutdown(telemetry::desligamento_ordenado())
        .await?;

    tracing::info!("servidor encerrado");

    Ok(())
}
