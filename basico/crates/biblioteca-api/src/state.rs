//! Estado compartilhado pelos handlers.

use std::sync::Arc;

use sqlx::SqlitePool;

use crate::service::Servico;
use crate::telemetry::Metricas;

/// Estado compartilhado pelos handlers, clonável e barato de copiar.
#[derive(Clone)]
pub struct AppState {
    /// Serviço com as regras de negócio.
    pub servico: Arc<Servico>,
    /// Pool usado pelo health check de prontidão.
    pub pool: SqlitePool,
    /// Registry Prometheus usado por `/metrics`.
    pub metricas: Metricas,
}

impl AppState {
    /// Monta o estado a partir do serviço, do pool e das métricas.
    pub fn novo(servico: Arc<Servico>, pool: SqlitePool, metricas: Metricas) -> Self {
        Self {
            servico,
            pool,
            metricas,
        }
    }
}
