//! DTOs de livro.

use biblioteca_core::autor::AutorId;
use biblioteca_core::erro::ErroDominio;
use biblioteca_core::livro::{AtualizarLivro, Livro, NovoLivro};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::service::Paginacao;

/// Corpo aceito em `POST /livros` e `PUT /livros/{id}`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivroRequest {
    /// Título do livro.
    pub titulo: String,
    /// ISBN com 10 ou 13 dígitos (hífens e espaços são aceitos).
    pub isbn: String,
    /// Ano de publicação.
    pub ano: i32,
    /// Autor do livro.
    pub autor_id: i64,
}

impl LivroRequest {
    /// Converte em [`NovoLivro`] aplicando as regras de validação.
    pub fn novo_livro(&self, ano_atual: i32) -> Result<NovoLivro, ErroDominio> {
        NovoLivro::novo(
            &self.titulo,
            &self.isbn,
            self.ano,
            AutorId::novo(self.autor_id),
            ano_atual,
        )
    }

    /// Converte em [`AtualizarLivro`] aplicando as regras de validação.
    pub fn atualizar_livro(&self, ano_atual: i32) -> Result<AtualizarLivro, ErroDominio> {
        AtualizarLivro::novo(
            &self.titulo,
            &self.isbn,
            self.ano,
            AutorId::novo(self.autor_id),
            ano_atual,
        )
    }
}

/// Livro devolvido pela API.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivroResponse {
    /// Identificador único.
    pub id: i64,
    /// Título normalizado.
    pub titulo: String,
    /// ISBN apenas com dígitos.
    pub isbn: String,
    /// Ano de publicação.
    pub ano: i32,
    /// Autor do livro.
    pub autor_id: i64,
    /// Indica se o livro pode ser emprestado agora.
    pub disponivel: bool,
}

impl From<Livro> for LivroResponse {
    fn from(livro: Livro) -> Self {
        Self {
            id: livro.id.valor(),
            titulo: livro.titulo,
            isbn: livro.isbn,
            ano: livro.ano,
            autor_id: livro.autor_id.valor(),
            disponivel: livro.disponivel,
        }
    }
}

/// Filtros aceitos em `GET /livros`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivroFiltrosQuery {
    /// Restringe a um autor.
    pub autor_id: Option<i64>,
    /// Restringe por disponibilidade.
    pub disponivel: Option<bool>,
    /// Busca por título ou ISBN.
    pub q: Option<String>,
    /// Quantidade máxima de itens.
    pub limite: Option<i64>,
    /// Quantidade de itens ignorada.
    pub offset: Option<i64>,
}

impl LivroFiltrosQuery {
    /// Valida e converte a paginação da query.
    pub fn paginacao(&self) -> Result<Paginacao, ApiError> {
        super::paginacao::PaginacaoQuery {
            limite: self.limite,
            offset: self.offset,
        }
        .paginacao()
    }
}
