//! Configuração da aplicação lida de variáveis de ambiente.
//!
//! Segredos (URLs com senha, `JWT_SECRET` e senha do admin) ficam em
//! [`SecretBox`], cujo `Debug` redige o conteúdo; só quem precisa chama
//! `expose_secret` por meio dos métodos de acesso.

use std::env;
use std::net::SocketAddr;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use axum::http::HeaderValue;
use secrecy::{ExposeSecret, SecretBox};
use serde::Deserialize;

/// Endereço padrão quando `APP_ADDR` não é informado.
const ENDERECO_PADRAO: &str = "0.0.0.0:8080";
/// URL padrão do Postgres em desenvolvimento local (role de menor privilégio).
const DATABASE_URL_PADRAO: &str =
    "postgres://biblioteca_app:biblioteca_app@localhost:5432/biblioteca";
/// URL padrão do RabbitMQ em desenvolvimento local.
const RABBITMQ_URL_PADRAO: &str = "amqp://guest:guest@localhost:5672/%2f";
/// Tamanho padrão do pool de conexões.
const MAX_CONEXOES_PADRAO: u32 = 10;
/// Tempo padrão de validade do access token, em segundos.
const JWT_EXPIRACAO_PADRAO_SEGUNDOS: u64 = 3600;
/// Intervalo padrão entre ciclos do relay do outbox.
const OUTBOX_INTERVALO_PADRAO_MS: u64 = 500;
/// Emissor padrão dos tokens JWT.
const JWT_EMISSOR_PADRAO: &str = "biblioteca-api";
/// Audiência padrão dos tokens JWT.
const JWT_AUDIENCIA_PADRAO: &str = "biblioteca-web";
/// Tamanho mínimo aceito para o segredo HMAC do JWT.
pub const JWT_SEGREDO_MINIMO_BYTES: usize = 32;

/// Ambiente de execução, definido por `APP_ENV`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ambiente {
    /// Desenvolvimento local: logs em texto e nível `info`.
    Desenvolvimento,
    /// Produção: logs em JSON e nível `info`.
    Producao,
}

impl Ambiente {
    /// Lê `APP_ENV`, aceitando `development`, `production` e `prod`.
    pub fn do_ambiente() -> Result<Self> {
        match env::var("APP_ENV").as_deref() {
            Ok("production" | "prod") => Ok(Self::Producao),
            Ok("development" | "dev" | "") | Err(_) => Ok(Self::Desenvolvimento),
            Ok(outro) => bail!("APP_ENV inválido: {outro}; use development ou production"),
        }
    }

    /// Indica se o ambiente é de produção.
    pub fn producao(self) -> bool {
        matches!(self, Self::Producao)
    }
}

/// Configuração da aplicação.
#[derive(Debug)]
pub struct Config {
    /// Endereço TCP em que o servidor escuta.
    pub endereco: SocketAddr,
    /// URL do Postgres usada pela API (role de menor privilégio).
    database_url: SecretBox<String>,
    /// URL usada apenas para aplicar migrations (role com DDL).
    migrate_database_url: Option<SecretBox<String>>,
    /// URL do RabbitMQ.
    rabbitmq_url: SecretBox<String>,
    /// Tamanho máximo do pool de conexões.
    pub max_conexoes: u32,
    /// Ambiente de execução.
    pub ambiente: Ambiente,
    /// Segredo HMAC-SHA256 para assinar os JWT.
    jwt_segredo: SecretBox<String>,
    /// `iss` dos tokens emitidos.
    pub jwt_emissor: String,
    /// `aud` dos tokens emitidos.
    pub jwt_audiencia: String,
    /// Validade dos tokens em segundos.
    pub jwt_expiracao_segundos: u64,
    /// Origens permitidas no CORS (`CORS_ALLOWED_ORIGINS`).
    pub cors_origens: Vec<HeaderValue>,
    /// Login do admin criado no bootstrap quando não há usuários.
    pub admin_usuario: Option<String>,
    /// Senha do admin criada no bootstrap (nunca logada).
    admin_senha: Option<SecretBox<String>>,
    /// Intervalo entre ciclos do relay do outbox.
    pub outbox_intervalo: Duration,
}

impl Config {
    /// Lê a configuração do ambiente.
    ///
    /// Variáveis obrigatórias:
    ///
    /// - `JWT_SECRET`: segredo com pelo menos 32 bytes.
    ///
    /// Variáveis opcionais (com padrão local): `APP_ADDR`, `DATABASE_URL`,
    /// `MIGRATE_DATABASE_URL`, `RABBITMQ_URL`, `APP_MAX_CONEXOES`, `APP_ENV`,
    /// `JWT_ISS`, `JWT_AUD`, `JWT_EXPIRATION_SECONDS`, `CORS_ALLOWED_ORIGINS`,
    /// `OUTBOX_INTERVALO_MS`, `ADMIN_USER`, `ADMIN_PASSWORD`.
    pub fn do_ambiente() -> Result<Self> {
        let endereco_bruto = env::var("APP_ADDR").unwrap_or_else(|_| ENDERECO_PADRAO.to_owned());
        let endereco = SocketAddr::from_str(&endereco_bruto)
            .with_context(|| format!("APP_ADDR inválido: {endereco_bruto}"))?;

        let database_url =
            env::var("DATABASE_URL").unwrap_or_else(|_| DATABASE_URL_PADRAO.to_owned());
        let migrate_database_url = env::var("MIGRATE_DATABASE_URL")
            .ok()
            .map(|valor| valor.trim().to_owned())
            .filter(|valor| !valor.is_empty());

        let rabbitmq_url =
            env::var("RABBITMQ_URL").unwrap_or_else(|_| RABBITMQ_URL_PADRAO.to_owned());

        let max_conexoes = match env::var("APP_MAX_CONEXOES") {
            Ok(valor) => valor
                .parse::<u32>()
                .context("APP_MAX_CONEXOES deve ser um número inteiro")?,
            Err(_) => MAX_CONEXOES_PADRAO,
        };

        let segredo =
            env::var("JWT_SECRET").context("JWT_SECRET é obrigatório (mínimo de 32 bytes)")?;
        if segredo.len() < JWT_SEGREDO_MINIMO_BYTES {
            bail!(
                "JWT_SECRET deve ter pelo menos {JWT_SEGREDO_MINIMO_BYTES} bytes; recebido {}",
                segredo.len()
            );
        }

        let jwt_emissor = env::var("JWT_ISS").unwrap_or_else(|_| JWT_EMISSOR_PADRAO.to_owned());
        let jwt_audiencia = env::var("JWT_AUD").unwrap_or_else(|_| JWT_AUDIENCIA_PADRAO.to_owned());
        let jwt_expiracao_segundos = match env::var("JWT_EXPIRATION_SECONDS") {
            Ok(valor) => valor
                .parse::<u64>()
                .context("JWT_EXPIRATION_SECONDS deve ser um inteiro")?,
            Err(_) => JWT_EXPIRACAO_PADRAO_SEGUNDOS,
        };
        if jwt_expiracao_segundos == 0 || jwt_expiracao_segundos > 86_400 {
            bail!("JWT_EXPIRATION_SECONDS deve estar entre 1 e 86400");
        }

        let cors_origens = parse_origens(&env::var("CORS_ALLOWED_ORIGINS").unwrap_or_default())?;

        let outbox_intervalo = match env::var("OUTBOX_INTERVALO_MS") {
            Ok(valor) => Duration::from_millis(
                valor
                    .parse::<u64>()
                    .context("OUTBOX_INTERVALO_MS deve ser um inteiro")?
                    .max(50),
            ),
            Err(_) => Duration::from_millis(OUTBOX_INTERVALO_PADRAO_MS),
        };

        let admin_usuario = env::var("ADMIN_USER").ok().filter(|v| !v.trim().is_empty());
        let admin_senha = env::var("ADMIN_PASSWORD")
            .ok()
            .filter(|v| !v.is_empty())
            .map(segredo_box);

        Ok(Self {
            endereco,
            database_url: segredo_box(database_url),
            migrate_database_url: migrate_database_url.map(segredo_box),
            rabbitmq_url: segredo_box(rabbitmq_url),
            max_conexoes: max_conexoes.max(1),
            ambiente: Ambiente::do_ambiente()?,
            jwt_segredo: segredo_box(segredo),
            jwt_emissor,
            jwt_audiencia,
            jwt_expiracao_segundos,
            cors_origens,
            admin_usuario,
            admin_senha,
            outbox_intervalo,
        })
    }

    /// Monta uma configuração explícita, usada pelos testes de integração.
    #[allow(clippy::too_many_arguments)]
    pub fn com_valores(
        endereco: SocketAddr,
        database_url: impl Into<String>,
        migrate_database_url: Option<String>,
        rabbitmq_url: impl Into<String>,
        max_conexoes: u32,
        segredo: impl Into<String>,
        emissor: impl Into<String>,
        audiencia: impl Into<String>,
        expiracao_segundos: u64,
        cors_origens: Vec<HeaderValue>,
        admin_usuario: Option<String>,
        admin_senha: Option<String>,
        outbox_intervalo: Duration,
    ) -> Self {
        Self {
            endereco,
            database_url: segredo_box(database_url.into()),
            migrate_database_url: migrate_database_url.map(segredo_box),
            rabbitmq_url: segredo_box(rabbitmq_url.into()),
            max_conexoes,
            ambiente: Ambiente::Desenvolvimento,
            jwt_segredo: segredo_box(segredo.into()),
            jwt_emissor: emissor.into(),
            jwt_audiencia: audiencia.into(),
            jwt_expiracao_segundos: expiracao_segundos,
            cors_origens,
            admin_usuario,
            admin_senha: admin_senha.map(segredo_box),
            outbox_intervalo,
        }
    }

    /// URL do banco usada pela API.
    pub fn database_url(&self) -> &str {
        self.database_url.expose_secret()
    }

    /// URL usada para migrations, quando configurada separadamente.
    pub fn migrate_database_url(&self) -> Option<&str> {
        self.migrate_database_url
            .as_ref()
            .map(|valor| valor.expose_secret().as_str())
    }

    /// URL do RabbitMQ.
    pub fn rabbitmq_url(&self) -> &str {
        self.rabbitmq_url.expose_secret()
    }

    /// Segredo HMAC para assinar e validar JWT.
    pub fn jwt_segredo(&self) -> &str {
        self.jwt_segredo.expose_secret()
    }

    /// Senha do admin de bootstrap, quando configurada.
    pub fn admin_senha(&self) -> Option<&str> {
        self.admin_senha
            .as_ref()
            .map(|valor| valor.expose_secret().as_str())
    }
}

/// Encapsula um segredo no `SecretBox`.
fn segredo_box(valor: String) -> SecretBox<String> {
    SecretBox::new(Box::new(valor))
}

/// Converte `CORS_ALLOWED_ORIGINS` em cabeçalhos `HeaderValue`.
fn parse_origens(valor: &str) -> Result<Vec<HeaderValue>> {
    valor
        .split(',')
        .map(str::trim)
        .filter(|origem| !origem.is_empty())
        .map(|origem| {
            HeaderValue::from_str(origem).with_context(|| format!("origem CORS inválida: {origem}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_origens;

    #[test]
    fn origens_cors_ignoram_espacos_e_vazios() {
        let origens =
            parse_origens("https://app.exemplo.com, http://localhost:5173, ").expect("válidas");

        assert_eq!(origens.len(), 2);
        assert_eq!(origens[0], "https://app.exemplo.com");
    }

    #[test]
    fn origem_cors_rejeita_caracteres_invalidos() {
        assert!(parse_origens("https://exemplo.com\nx").is_err());
    }
}
