//! API HTTP intermediária da biblioteca do desafio final do curso Let's Rust.
//!
//! O crate expõe os módulos da aplicação para que o binário (`main.rs`) apenas
//! componha as peças e para que os testes de integração montem o `Router` com
//! `tower::ServiceExt::oneshot`.
//!
//! A separação de responsabilidades é rígida:
//!
//! - [`routes`] só lida com HTTP, autenticação e autorização;
//! - [`service`] só lida com regras de negócio e transações;
//! - [`repo`] é o único lugar com SQL;
//! - [`dto`] converte JSON para o domínio e o domínio para JSON;
//! - [`messaging`] contém a topologia RabbitMQ, o relay do outbox e o
//!   consumidor idempotente.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod app;
pub mod auth;
pub mod config;
pub mod db;
pub mod dto;
pub mod error;
pub mod import;
pub mod messaging;
pub mod repo;
pub mod routes;
pub mod service;
pub mod state;
pub mod telemetry;
