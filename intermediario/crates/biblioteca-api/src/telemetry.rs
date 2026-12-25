//! Telemetria: logs estruturados, request id, métricas e shutdown.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::config::Config;
use anyhow::{Result, anyhow};
use axum::extract::{MatchedPath, Request};
use axum::http::{HeaderMap, HeaderName, HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use tower_http::request_id::{MakeRequestId, RequestId};
use tracing_subscriber::EnvFilter;

/// Nome do header usado para correlação de requisições.
pub const CABECALHO_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

static REGISTRY: OnceLock<std::result::Result<PrometheusHandle, String>> = OnceLock::new();
static SEQUENCIA_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

/// Inicializa o `tracing` com filtro por `RUST_LOG`.
///
/// Em produção (`APP_ENV=production`) os logs saem em JSON, prontos para
/// agregadores; em desenvolvimento saem em texto legível.
pub fn iniciar(config: &Config) -> Result<()> {
    let filtro = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let resultado = if config.ambiente.producao() {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(filtro)
            .try_init()
    } else {
        tracing_subscriber::fmt().with_env_filter(filtro).try_init()
    };

    // `try_init` falha se um subscriber global já estiver instalado; em testes
    // isso é esperado e não deve derrubar o processo.
    let _ = resultado;

    Ok(())
}

/// Handle do registry Prometheus usado pelo endpoint `/metrics`.
#[derive(Debug, Clone)]
pub struct Metricas {
    handle: PrometheusHandle,
}

impl Metricas {
    /// Instala (uma única vez por processo) e devolve o registry de métricas.
    pub fn global() -> Result<Self> {
        let registro = REGISTRY.get_or_init(|| {
            PrometheusBuilder::new()
                .install_recorder()
                .map_err(|erro| erro.to_string())
        });

        match registro {
            Ok(handle) => Ok(Self {
                handle: handle.clone(),
            }),
            Err(mensagem) => Err(anyhow!("não foi possível instalar as métricas: {mensagem}")),
        }
    }

    /// Renderiza as métricas no formato texto do Prometheus.
    pub fn render(&self) -> String {
        self.handle.render()
    }
}

/// Gera identificadores curtos e estáveis para correlacionar logs.
#[derive(Debug, Clone, Copy, Default)]
pub struct GeradorRequestId;

impl MakeRequestId for GeradorRequestId {
    fn make_request_id<B>(&mut self, _requisicao: &Request<B>) -> Option<RequestId> {
        let sequencia = SEQUENCIA_REQUEST_ID.fetch_add(1, Ordering::Relaxed);
        let valor = HeaderValue::from_str(&format!("{sequencia:016x}")).ok()?;
        Some(RequestId::new(valor))
    }
}

/// Lê o `x-request-id` da requisição ou devolve um valor de fallback.
pub fn request_id(cabecalhos: &HeaderMap) -> String {
    cabecalhos
        .get(&CABECALHO_REQUEST_ID)
        .and_then(|valor| valor.to_str().ok())
        .map(str::trim)
        .filter(|valor| !valor.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "req-{}",
                SEQUENCIA_REQUEST_ID.fetch_add(1, Ordering::Relaxed)
            )
        })
}

/// Middleware que registra latência e contagem de requisições.
pub async fn registrar_metricas(requisicao: Request, proximo: Next) -> Response {
    let metodo = requisicao.method().clone();
    let caminho = requisicao
        .extensions()
        .get::<MatchedPath>()
        .map(|matched| matched.as_str().to_owned())
        .unwrap_or_else(|| "nao_encontrada".to_owned());

    let inicio = Instant::now();
    let resposta = proximo.run(requisicao).await;
    let status = resposta.status().as_u16().to_string();
    let metodo = metodo.as_str().to_owned();

    metrics::counter!(
        "http_requests_total",
        "method" => metodo.clone(),
        "path" => caminho.clone(),
        "status" => status,
    )
    .increment(1);

    metrics::histogram!(
        "http_request_duration_seconds",
        "method" => metodo,
        "path" => caminho,
    )
    .record(inicio.elapsed().as_secs_f64());

    resposta
}

/// Middleware com cabeçalhos de segurança básicos.
pub async fn cabecalhos_seguranca(requisicao: Request, proximo: Next) -> Response {
    let mut resposta = proximo.run(requisicao).await;
    let cabecalhos = resposta.headers_mut();
    cabecalhos.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    cabecalhos.insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static("DENY"),
    );
    cabecalhos.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    cabecalhos.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static("default-src 'none'"),
    );

    resposta
}

/// Aguarda `SIGINT` ou `SIGTERM` para encerrar o servidor com drenagem.
pub async fn desligamento_ordenado() {
    let ctrl_c = async {
        if let Err(erro) = tokio::signal::ctrl_c().await {
            tracing::error!(%erro, "falha ao escutar SIGINT");
        }
    };

    #[cfg(unix)]
    let terminar = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sinal) => {
                sinal.recv().await;
            }
            Err(erro) => {
                tracing::error!(%erro, "falha ao escutar SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminar = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => tracing::info!("SIGINT recebido, encerrando"),
        () = terminar => tracing::info!("SIGTERM recebido, encerrando"),
    }
}
