//! DTOs de usuário.

use biblioteca_core::usuario::{Papel, Usuario};
use serde::{Deserialize, Serialize};

/// Corpo aceito em `POST /usuarios`.
#[derive(Debug, Deserialize)]
pub struct UsuarioRequest {
    /// Login do usuário.
    pub usuario: String,
    /// Senha em texto puro.
    pub senha: String,
    /// Papel: `admin`, `bibliotecario` ou `leitor`.
    pub papel: String,
}

/// Usuário devolvido pela API, sem dados de credencial.
#[derive(Debug, Clone, Serialize)]
pub struct UsuarioResponse {
    /// Identificador único.
    pub id: i64,
    /// Login do usuário.
    pub usuario: String,
    /// Papel do usuário.
    pub papel: &'static str,
}

impl From<Usuario> for UsuarioResponse {
    fn from(usuario: Usuario) -> Self {
        Self {
            id: usuario.id.valor(),
            usuario: usuario.usuario,
            papel: usuario.papel.como_str(),
        }
    }
}

/// Converte o papel textual do DTO no enum de domínio.
pub fn papel_do_texto(texto: &str) -> Result<Papel, String> {
    texto.parse::<Papel>()
}
