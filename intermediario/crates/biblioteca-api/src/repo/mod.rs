//! Acesso ao banco de dados — este é o único módulo com SQL.
//!
//! As funções recebem uma conexão (ou transação) já aberta pelo serviço para
//! que a camada de negócio controle o escopo das transações.

pub mod auditoria;
pub mod autor;
pub mod emprestimo;
pub mod livro;
pub mod outbox;
pub mod usuario;

use thiserror::Error;

/// Erros de acesso ao banco.
#[derive(Debug, Error)]
pub enum ErroRepositorio {
    /// Falha devolvida pelo Postgres.
    #[error("falha no banco de dados: {0}")]
    Banco(#[from] sqlx::Error),
}

impl ErroRepositorio {
    /// Indica violação de restrição única (SQLSTATE 23505).
    pub fn eh_violacao_unica(&self) -> bool {
        match self {
            Self::Banco(sqlx::Error::Database(erro)) => {
                erro.is_unique_violation() || erro.code().as_deref() == Some("23505")
            }
            _ => false,
        }
    }

    /// Indica violação de chave estrangeira (SQLSTATE 23503).
    pub fn eh_violacao_estrangeira(&self) -> bool {
        match self {
            Self::Banco(sqlx::Error::Database(erro)) => {
                erro.is_foreign_key_violation() || erro.code().as_deref() == Some("23503")
            }
            _ => false,
        }
    }
}
