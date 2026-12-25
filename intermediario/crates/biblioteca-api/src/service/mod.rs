//! Regras de negócio e orquestração de transações.

pub mod auditoria;
pub mod autor;
pub mod emprestimo;
pub mod livro;
pub mod usuario;

use biblioteca_core::erro::ErroDominio;
use sqlx::PgPool;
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
    /// Requisição estruturalmente inválida (ex.: cabeçalho CSV).
    #[error("{0}")]
    RequisicaoInvalida(String),
    /// Falha interna que não é de banco nem de domínio.
    #[error("{0}")]
    Interno(String),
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
/// O serviço é a única camada que abre transações: cada operação de escrita
/// roda em uma transação curta com auditoria (e outbox, quando aplicável).
#[derive(Debug, Clone)]
pub struct Servico {
    pub(crate) pool: PgPool,
}

impl Servico {
    /// Cria o serviço ligado ao pool informado.
    pub fn novo(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Pool usado pelo serviço e pelo health check.
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

/// Converte `autorId` inexistente em violação de regra (422), não 404.
pub(crate) fn autor_inexistente(id: i64) -> ErroServico {
    ErroDominio::validacao("autorId", format!("autor {id} não encontrado")).into()
}
