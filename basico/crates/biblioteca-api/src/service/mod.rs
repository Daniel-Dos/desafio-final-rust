//! Regras de negócio e orquestração de transações.

pub mod autor;
pub mod emprestimo;
pub mod livro;

use biblioteca_core::erro::ErroDominio;
use sqlx::SqlitePool;
use thiserror::Error;

use crate::repo::ErroRepositorio;

/// Erros da camada de serviço.
#[derive(Debug, Error)]
pub enum ErroServico {
    /// Regra de negócio violada.
    #[error(transparent)]
    Dominio(#[from] ErroDominio),
    /// Falha inesperada de acesso ao banco.
    #[error(transparent)]
    Repositorio(#[from] ErroRepositorio),
}

impl From<sqlx::Error> for ErroServico {
    fn from(erro: sqlx::Error) -> Self {
        Self::Repositorio(erro.into())
    }
}

/// Paginação aplicada às listagens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paginacao {
    /// Quantidade máxima de itens devolvida.
    pub limite: i64,
    /// Quantidade de itens ignorada.
    pub offset: i64,
}

impl Paginacao {
    /// Limite usado quando o cliente não informa `limite`.
    pub const LIMITE_PADRAO: i64 = 20;
    /// Limite máximo aceito em `limite`.
    pub const LIMITE_MAXIMO: i64 = 100;
}

/// Serviço com as regras de negócio da biblioteca.
///
/// O serviço é a única camada que abre transações: as leituras de pré-checagem
/// usam uma conexão avulsa e as escritas acontecem em transações curtas, o que
/// evita conflito de snapshot no SQLite em WAL.
#[derive(Debug, Clone)]
pub struct Servico {
    pool: SqlitePool,
}

impl Servico {
    /// Cria o serviço ligado ao pool informado.
    pub fn novo(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Pool usado pelo serviço e pelo health check.
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
}
