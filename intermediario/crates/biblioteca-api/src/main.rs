//! Binário da API: composição das peças e ciclo de vida da aplicação.

#![forbid(unsafe_code)]

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use biblioteca_api::{
    app, config::Config, db, messaging, service::Servico, state::AppState, telemetry,
};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<()> {
    let config = Arc::new(Config::do_ambiente()?);
    telemetry::iniciar(&config)?;

    let pool = db::conectar(&config).await?;
    let metricas = telemetry::Metricas::global()?;

    let servico = Arc::new(Servico::novo(pool.clone()));
    servico
        .garantir_admin(config.admin_usuario.as_deref(), config.admin_senha())
        .await
        .context("falha no bootstrap do admin inicial")?;

    let estado = AppState::novo(servico, pool.clone(), metricas, Arc::clone(&config));
    let aplicacao = app::router(estado);

    let token = CancellationToken::new();
    let workers = messaging::iniciar_workers(pool.clone(), Arc::clone(&config), token.clone());

    let ouvinte = tokio::net::TcpListener::bind(config.endereco)
        .await
        .with_context(|| format!("não foi possível escutar em {}", config.endereco))?;
    tracing::info!(
        endereco = %config.endereco,
        ambiente = ?config.ambiente,
        "biblioteca-api iniciada"
    );

    let resultado = axum::serve(ouvinte, aplicacao)
        .with_graceful_shutdown(telemetry::desligamento_ordenado())
        .await
        .context("falha ao servir HTTP");

    token.cancel();
    let _ = tokio::time::timeout(Duration::from_secs(5), workers).await;
    let _ = tokio::time::timeout(Duration::from_secs(5), pool.close()).await;

    tracing::info!("servidor encerrado");
    resultado?;
    Ok(())
}
