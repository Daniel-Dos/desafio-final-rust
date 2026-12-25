//! Estado compartilhado pelos handlers.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;
use crate::service::Servico;
use crate::telemetry::Metricas;

/// Estado compartilhado pelos handlers, clonável e barato de copiar.
#[derive(Clone)]
pub struct AppState {
    /// Serviço com as regras de negócio.
    pub servico: Arc<Servico>,
    /// Pool usado pelo health check de prontidão.
    pub pool: PgPool,
    /// Registry Prometheus usado por `/metrics`.
    pub metricas: Metricas,
    /// Configuração da aplicação (usada pelo health check do broker).
    pub config: Arc<Config>,
}

impl AppState {
    /// Monta o estado a partir do serviço, do pool, das métricas e da config.
    pub fn novo(
        servico: Arc<Servico>,
        pool: PgPool,
        metricas: Metricas,
        config: Arc<Config>,
    ) -> Self {
        Self {
            servico,
            pool,
            metricas,
            config,
        }
    }
}
