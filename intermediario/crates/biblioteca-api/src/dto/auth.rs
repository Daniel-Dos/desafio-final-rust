//! DTOs de autenticação.

use serde::{Deserialize, Serialize};

/// Corpo aceito em `POST /auth/login`.
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    /// Login do usuário.
    pub usuario: String,
    /// Senha em texto puro.
    pub senha: String,
}

/// Token emitido por `POST /auth/login`.
#[derive(Debug, Serialize)]
pub struct LoginResponse {
    /// JWT assinado com HS256.
    pub access_token: String,
    /// Esquema de autenticação (`Bearer`).
    pub token_type: &'static str,
    /// Validade do token em segundos.
    pub expires_in: u64,
}
