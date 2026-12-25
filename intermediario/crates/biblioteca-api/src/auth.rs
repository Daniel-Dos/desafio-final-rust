//! Autenticação: hash Argon2id, emissão/validação de JWT e extractor.

use std::str::FromStr;
use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use biblioteca_core::usuario::Papel;
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode, get_current_timestamp,
};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::error::ApiError;
use crate::state::AppState;

/// Claims assinadas no JWT.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    /// Login do usuário.
    pub sub: String,
    /// Papel do usuário no formato estável do banco.
    pub papel: String,
    /// Emissor do token.
    pub iss: String,
    /// Audiência do token.
    pub aud: String,
    /// Expiração em timestamp Unix (segundos).
    pub exp: usize,
}

/// Usuário autenticado extraído do header `Authorization`.
#[derive(Debug, Clone)]
pub struct Autenticado {
    /// Login do usuário.
    pub usuario: String,
    /// Papel extraído das claims validadas.
    pub papel: Papel,
}

impl Autenticado {
    /// Exige papel de admin.
    pub fn exigir_admin(&self) -> Result<(), ApiError> {
        if self.papel.administra() {
            Ok(())
        } else {
            Err(ApiError::proibido())
        }
    }

    /// Exige papel que gerencia o catálogo (admin ou bibliotecário).
    pub fn exigir_catalogo(&self) -> Result<(), ApiError> {
        if self.papel.gerencia_catalogo() {
            Ok(())
        } else {
            Err(ApiError::proibido())
        }
    }
}

/// Gera o hash Argon2id de uma senha em texto puro.
///
/// É uma operação CPU-bound: quem chama deve rodar em `spawn_blocking`.
pub fn gerar_hash(senha: &str) -> Result<String, ApiError> {
    Argon2::default()
        .hash_password(senha.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|erro| ApiError::interno(format!("falha ao gerar hash: {erro}")))
}

/// Verifica uma senha contra um hash PHC guardado no banco.
///
/// Hash corrompido ou senha errada devolvem `false`.
pub fn verificar_senha(senha: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(senha.as_bytes(), &parsed)
        .is_ok()
}

/// Hash falso usado quando o usuário não existe, para equalizar o tempo.
pub fn hash_falso() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| {
        Argon2::default()
            .hash_password(b"senha-falsa-para-equalizar-tempo")
            .map(|hash| hash.to_string())
            .unwrap_or_default()
    })
}

/// Emite um JWT HS256 para o usuário e papel informados.
pub fn emitir_token(config: &Config, usuario: &str, papel: Papel) -> Result<String, ApiError> {
    let agora = get_current_timestamp() as usize;
    let exp = agora.saturating_add(config.jwt_expiracao_segundos as usize);
    let claims = Claims {
        sub: usuario.to_owned(),
        papel: papel.como_str().to_owned(),
        iss: config.jwt_emissor.clone(),
        aud: config.jwt_audiencia.clone(),
        exp,
    };

    let chave = EncodingKey::from_secret(config.jwt_segredo().as_bytes())
        .map_err(|erro| ApiError::interno(format!("segredo JWT inválido: {erro}")))?;
    encode(&Header::new(Algorithm::HS256), &claims, &chave)
        .map_err(|erro| ApiError::interno(format!("falha ao emitir token: {erro}")))
}

/// Valida assinatura, algoritmo e claims e devolve o usuário autenticado.
pub fn validar_token(config: &Config, token: &str) -> Option<Autenticado> {
    let mut validacao = Validation::new(Algorithm::HS256);
    validacao.set_issuer(&[config.jwt_emissor.as_str()]);
    validacao.set_audience(&[config.jwt_audiencia.as_str()]);
    validacao.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);

    let chave = DecodingKey::from_secret(config.jwt_segredo().as_bytes()).ok()?;
    let dados = decode::<Claims>(token, &chave, &validacao).ok()?;

    let papel = Papel::from_str(&dados.claims.papel).ok()?;
    Some(Autenticado {
        usuario: dados.claims.sub,
        papel,
    })
}

impl FromRequestParts<AppState> for Autenticado {
    type Rejection = ApiError;

    async fn from_request_parts(
        partes: &mut Parts,
        estado: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = partes
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|valor| valor.to_str().ok())
            .and_then(|valor| valor.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|valor| !valor.is_empty())
            .ok_or_else(|| ApiError::nao_autenticado("token-ausente", "token ausente"))?;

        validar_token(&estado.config, token)
            .ok_or_else(|| ApiError::nao_autenticado("token-invalido", "token inválido"))
    }
}

#[cfg(test)]
mod tests {
    use super::{emitir_token, gerar_hash, validar_token, verificar_senha};
    use crate::config::Config;
    use biblioteca_core::usuario::Papel;
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Duration;

    fn config(segredo: &str) -> Config {
        Config::com_valores(
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            "postgres://localhost/db",
            None,
            "amqp://localhost/%2f",
            1,
            segredo,
            "biblioteca-api",
            "biblioteca-web",
            3600,
            Vec::new(),
            None,
            None,
            Duration::from_millis(100),
        )
    }

    #[test]
    fn hash_argon2id_aceita_senha_correta() {
        let hash = gerar_hash("senha-forte-123").expect("hash");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verificar_senha("senha-forte-123", &hash));
        assert!(!verificar_senha("senha-errada-123", &hash));
        assert!(!verificar_senha("senha-forte-123", "nao-e-phc"));
    }

    #[test]
    fn token_valido_carrega_usuario_e_papel() {
        let config = config("segredo-de-teste-com-mais-de-32-bytes");
        let token = emitir_token(&config, "ana", Papel::Bibliotecario).expect("token");
        let autenticado = validar_token(&config, &token).expect("token válido");

        assert_eq!(autenticado.usuario, "ana");
        assert_eq!(autenticado.papel, Papel::Bibliotecario);
    }

    #[test]
    fn token_com_segredo_diferente_e_rejeitado() {
        let emissor = config("segredo-de-teste-com-mais-de-32-bytes");
        let validador = config("outro-segredo-de-teste-com-32-bytes");
        let token = emitir_token(&emissor, "ana", Papel::Admin).expect("token");

        assert!(validar_token(&validador, &token).is_none());
    }
}
