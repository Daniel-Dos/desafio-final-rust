//! SQL e mapeamento de linhas de usuários.

use biblioteca_core::usuario::{Papel, Usuario, UsuarioId};
use sqlx::{FromRow, PgConnection};
use std::str::FromStr;

use super::ErroRepositorio;

/// Linha da tabela `usuarios`.
#[derive(Debug, FromRow)]
struct UsuarioLinha {
    id: i64,
    usuario: String,
    papel: String,
}

impl TryFrom<UsuarioLinha> for Usuario {
    type Error = ErroRepositorio;

    fn try_from(linha: UsuarioLinha) -> Result<Self, Self::Error> {
        let papel = Papel::from_str(&linha.papel).map_err(|_| {
            ErroRepositorio::Banco(sqlx::Error::Decode(
                format!("papel inválido no banco: {}", linha.papel).into(),
            ))
        })?;
        Ok(Self {
            id: UsuarioId::novo(linha.id),
            usuario: linha.usuario,
            papel,
        })
    }
}

/// Credencial usada apenas no login.
#[derive(Debug, FromRow)]
pub struct Credencial {
    /// Identificador do usuário.
    pub id: i64,
    /// Login.
    pub usuario: String,
    /// Hash Argon2id da senha.
    pub senha_hash: String,
    /// Papel textual.
    pub papel: String,
}

/// Insere um usuário com o hash já calculado.
pub async fn criar(
    conexao: &mut PgConnection,
    usuario: &str,
    senha_hash: &str,
    papel: Papel,
) -> Result<Usuario, ErroRepositorio> {
    let linha = sqlx::query_as::<_, UsuarioLinha>(
        "INSERT INTO usuarios (usuario, senha_hash, papel) VALUES ($1, $2, $3) \
         RETURNING id, usuario, papel",
    )
    .bind(usuario)
    .bind(senha_hash)
    .bind(papel.como_str())
    .fetch_one(&mut *conexao)
    .await?;

    Usuario::try_from(linha)
}

/// Busca a credencial pelo login.
pub async fn buscar_credencial(
    conexao: &mut PgConnection,
    usuario: &str,
) -> Result<Option<Credencial>, ErroRepositorio> {
    let credencial = sqlx::query_as::<_, Credencial>(
        "SELECT id, usuario, senha_hash, papel FROM usuarios WHERE usuario = $1",
    )
    .bind(usuario)
    .fetch_optional(&mut *conexao)
    .await?;

    Ok(credencial)
}

/// Busca um usuário pelo identificador.
pub async fn buscar(
    conexao: &mut PgConnection,
    id: i64,
) -> Result<Option<Usuario>, ErroRepositorio> {
    let linha =
        sqlx::query_as::<_, UsuarioLinha>("SELECT id, usuario, papel FROM usuarios WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *conexao)
            .await?;

    linha.map(Usuario::try_from).transpose()
}

/// Lista usuários em ordem de identificador.
pub async fn listar(
    conexao: &mut PgConnection,
    limite: i64,
    offset: i64,
) -> Result<Vec<Usuario>, ErroRepositorio> {
    let linhas = sqlx::query_as::<_, UsuarioLinha>(
        "SELECT id, usuario, papel FROM usuarios ORDER BY id LIMIT $1 OFFSET $2",
    )
    .bind(limite)
    .bind(offset)
    .fetch_all(&mut *conexao)
    .await?;

    linhas.into_iter().map(Usuario::try_from).collect()
}

/// Conta quantos usuários existem.
pub async fn contar(conexao: &mut PgConnection) -> Result<i64, ErroRepositorio> {
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM usuarios")
        .fetch_one(&mut *conexao)
        .await?;
    Ok(total)
}
