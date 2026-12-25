//! DTOs da importação CSV de livros.

use serde::Serialize;

/// Relatório devolvido por `POST /livros/importar`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ImportacaoResponse {
    /// Quantos livros foram gravados.
    pub importados: usize,
    /// Quantas linhas foram recusadas.
    pub rejeitados: usize,
    /// Detalhe de cada linha recusada.
    pub erros: Vec<ErroImportacaoResponse>,
}

/// Erro de uma linha do CSV.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ErroImportacaoResponse {
    /// Número da linha no CSV (o cabeçalho é a linha 1).
    pub linha: usize,
    /// Motivo da rejeição.
    pub motivo: String,
}
