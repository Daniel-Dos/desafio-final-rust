//! Acesso ao banco de dados — este é o único módulo com SQL.
//!
//! As funções recebem uma conexão (ou transação) já aberta pelo serviço para
//! que a camada de negócio controle o escopo das transações.

pub mod autor;
pub mod emprestimo;
pub mod livro;

use thiserror::Error;

/// Erros de acesso ao banco.
#[derive(Debug, Error)]
pub enum ErroRepositorio {
    /// Falha devolvida pelo SQLite.
    #[error("falha no banco de dados: {0}")]
    Banco(#[from] sqlx::Error),
    /// Data gravada fora do formato RFC 3339.
    #[error("data inválida no banco de dados: {0}")]
    Data(#[from] chrono::ParseError),
    /// Ano gravado fora do intervalo representável por `i32`.
    #[error("ano inválido no banco de dados: {0}")]
    Ano(i64),
}

impl ErroRepositorio {
    /// Indica violação de restrição única (ISBN ou empréstimo ativo).
    pub fn eh_violacao_unica(&self) -> bool {
        match self {
            Self::Banco(sqlx::Error::Database(erro)) => erro.is_unique_violation(),
            _ => false,
        }
    }

    /// Indica violação de chave estrangeira (`ON DELETE RESTRICT`).
    pub fn eh_violacao_estrangeira(&self) -> bool {
        match self {
            Self::Banco(sqlx::Error::Database(erro)) => erro.is_foreign_key_violation(),
            _ => false,
        }
    }
}

/// Converte texto RFC 3339 gravado no banco em data UTC.
pub(crate) fn data_de_texto(texto: &str) -> Result<chrono::DateTime<chrono::Utc>, ErroRepositorio> {
    Ok(chrono::DateTime::parse_from_rfc3339(texto)?.with_timezone(&chrono::Utc))
}

/// Serializa uma data UTC no formato RFC 3339 com segundos.
pub(crate) fn data_para_texto(data: chrono::DateTime<chrono::Utc>) -> String {
    data.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
