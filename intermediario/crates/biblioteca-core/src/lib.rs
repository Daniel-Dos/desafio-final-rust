//! Domínio da API da biblioteca do desafio final do curso Let's Rust.
//!
//! Este crate concentra as regras de negócio puras: tipos de domínio,
//! validações e erros. Ele não conhece HTTP nem banco de dados — `axum`,
//! `sqlx`, `tokio` e `serde` ficam de fora de propósito, para manter o domínio
//! testável, estável e independente das escolhas de infraestrutura.
//!
//! A conversão entre os tipos daqui e os DTOs HTTP é responsabilidade do crate
//! `biblioteca-api`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod autor;
pub mod emprestimo;
pub mod erro;
pub mod livro;
pub mod usuario;
pub mod validacao;
