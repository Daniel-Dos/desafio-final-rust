//! DTOs de autor.

use biblioteca_core::autor::Autor;
use serde::{Deserialize, Serialize};

/// Corpo aceito em `POST /autores`.
#[derive(Debug, Deserialize)]
pub struct AutorRequest {
    /// Nome do autor.
    pub nome: String,
}

/// Autor devolvido pela API.
#[derive(Debug, Clone, Serialize)]
pub struct AutorResponse {
    /// Identificador único.
    pub id: i64,
    /// Nome normalizado.
    pub nome: String,
}

impl From<Autor> for AutorResponse {
    fn from(autor: Autor) -> Self {
        Self {
            id: autor.id.valor(),
            nome: autor.nome,
        }
    }
}
