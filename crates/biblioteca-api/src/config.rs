//! Configuração da aplicação lida de variáveis de ambiente.

use std::env;
use std::net::SocketAddr;
use std::str::FromStr;

use anyhow::{Context, Result};
use serde::Deserialize;

/// Endereço padrão quando `APP_ADDR` não é informado.
const ENDERECO_PADRAO: &str = "0.0.0.0:8080";
/// URL padrão do banco quando `DATABASE_URL` não é informada.
const DATABASE_URL_PADRAO: &str = "sqlite://data/biblioteca.db";
/// Tamanho padrão do pool de conexões.
const MAX_CONEXOES_PADRAO: u32 = 5;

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
            Ok(outro) => Err(anyhow::anyhow!(
                "APP_ENV inválido: {outro}; use development ou production"
            )),
        }
    }

    /// Indica se o ambiente é de produção.
    pub fn producao(self) -> bool {
        matches!(self, Self::Producao)
    }
}

/// Configuração da aplicação.
#[derive(Debug, Clone)]
pub struct Config {
    /// Endereço TCP em que o servidor escuta.
    pub endereco: SocketAddr,
    /// URL do banco SQLite (`sqlite://caminho/arquivo.db`).
    pub database_url: String,
    /// Tamanho máximo do pool de conexões.
    pub max_conexoes: u32,
    /// Ambiente de execução.
    pub ambiente: Ambiente,
}

impl Config {
    /// Lê a configuração do ambiente aplicando padrões para uso local.
    ///
    /// Variáveis reconhecidas:
    ///
    /// - `APP_ADDR`: endereço de escuta (padrão `0.0.0.0:8080`);
    /// - `DATABASE_URL`: URL do SQLite (padrão `sqlite://data/biblioteca.db`);
    /// - `APP_ENV`: `development` (padrão) ou `production`;
    /// - `APP_MAX_CONEXOES`: tamanho do pool (padrão `5`).
    ///
    /// `RUST_LOG` é lida pela camada de telemetria.
    pub fn do_ambiente() -> Result<Self> {
        let endereco_bruto = env::var("APP_ADDR").unwrap_or_else(|_| ENDERECO_PADRAO.to_owned());
        let endereco = SocketAddr::from_str(&endereco_bruto)
            .with_context(|| format!("APP_ADDR inválido: {endereco_bruto}"))?;

        let database_url =
            env::var("DATABASE_URL").unwrap_or_else(|_| DATABASE_URL_PADRAO.to_owned());

        let max_conexoes = match env::var("APP_MAX_CONEXOES") {
            Ok(valor) => valor
                .parse::<u32>()
                .context("APP_MAX_CONEXOES deve ser um número inteiro")?,
            Err(_) => MAX_CONEXOES_PADRAO,
        };

        Ok(Self {
            endereco,
            database_url,
            max_conexoes: max_conexoes.max(1),
            ambiente: Ambiente::do_ambiente()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Ambiente, Config};

    #[test]
    fn configuracao_expoe_campos_publicos() {
        let config = Config {
            endereco: "127.0.0.1:0".parse().expect("endereço válido"),
            database_url: "sqlite::memory:".to_owned(),
            max_conexoes: 2,
            ambiente: Ambiente::Desenvolvimento,
        };

        assert_eq!(config.max_conexoes, 2);
        assert!(!config.ambiente.producao());
    }
}
