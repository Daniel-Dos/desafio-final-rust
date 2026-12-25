//! DTOs de empréstimo.

use biblioteca_core::emprestimo::{Emprestimo, NovoEmprestimo, StatusEmprestimo};
use biblioteca_core::erro::ErroDominio;
use biblioteca_core::livro::LivroId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::service::Paginacao;

/// Corpo aceito em `POST /emprestimos`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmprestimoRequest {
    /// Livro a ser emprestado.
    pub livro_id: i64,
    /// Nome de quem pega o livro.
    pub leitor: String,
    /// Data prevista de devolução em RFC 3339.
    pub devolucao_prevista: DateTime<Utc>,
}

impl EmprestimoRequest {
    /// Converte em [`NovoEmprestimo`] aplicando as regras de prazo.
    pub fn para_dominio(&self, agora: DateTime<Utc>) -> Result<NovoEmprestimo, ErroDominio> {
        NovoEmprestimo::novo(
            LivroId::novo(self.livro_id),
            &self.leitor,
            self.devolucao_prevista,
            agora,
        )
    }
}

/// Empréstimo devolvido pela API.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmprestimoResponse {
    /// Identificador único.
    pub id: i64,
    /// Livro emprestado.
    pub livro_id: i64,
    /// Título do livro.
    pub livro_titulo: String,
    /// Nome de quem pegou o livro.
    pub leitor: String,
    /// Data do empréstimo.
    pub emprestado_em: DateTime<Utc>,
    /// Data prevista de devolução.
    pub devolucao_prevista: DateTime<Utc>,
    /// Data efetiva da devolução, quando houver.
    pub devolvido_em: Option<DateTime<Utc>>,
    /// Status derivado de `devolvido_em`.
    pub status: &'static str,
}

impl From<Emprestimo> for EmprestimoResponse {
    fn from(emprestimo: Emprestimo) -> Self {
        let status = emprestimo.status().como_str();
        Self {
            id: emprestimo.id.valor(),
            livro_id: emprestimo.livro_id.valor(),
            livro_titulo: emprestimo.livro_titulo,
            leitor: emprestimo.leitor,
            emprestado_em: emprestimo.emprestado_em,
            devolucao_prevista: emprestimo.devolucao_prevista,
            devolvido_em: emprestimo.devolvido_em,
            status,
        }
    }
}

/// Filtros aceitos em `GET /emprestimos`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmprestimoFiltrosQuery {
    /// `ativo` ou `devolvido`.
    pub status: Option<String>,
    /// Restringe a um livro.
    pub livro_id: Option<i64>,
    /// Quantidade máxima de itens.
    pub limite: Option<i64>,
    /// Quantidade de itens ignorada.
    pub offset: Option<i64>,
}

impl EmprestimoFiltrosQuery {
    /// Converte o filtro de status, rejeitando valores desconhecidos com 400.
    pub fn status(&self) -> Result<Option<StatusEmprestimo>, ApiError> {
        match self.status.as_deref() {
            None => Ok(None),
            Some("ativo") => Ok(Some(StatusEmprestimo::Ativo)),
            Some("devolvido") => Ok(Some(StatusEmprestimo::Devolvido)),
            Some(outro) => Err(ApiError::requisicao_invalida(format!(
                "status inválido: {outro}; use ativo ou devolvido"
            ))),
        }
    }

    /// Valida e converte a paginação da query.
    pub fn paginacao(&self) -> Result<Paginacao, ApiError> {
        super::paginacao::PaginacaoQuery {
            limite: self.limite,
            offset: self.offset,
        }
        .paginacao()
    }
}
