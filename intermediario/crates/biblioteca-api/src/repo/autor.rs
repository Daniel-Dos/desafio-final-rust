//! SQL e mapeamento de linhas de autores.

use biblioteca_core::autor::{Autor, AutorId};
use sqlx::{FromRow, PgConnection};

use super::ErroRepositorio;

/// Linha da tabela `autores`.
#[derive(Debug, FromRow)]
struct AutorLinha {
    id: i64,
    nome: String,
}

impl From<AutorLinha> for Autor {
    fn from(linha: AutorLinha) -> Self {
        Self {
            id: AutorId::novo(linha.id),
            nome: linha.nome,
        }
    }
}

/// Insere um autor e devolve o registro criado.
pub async fn criar(conexao: &mut PgConnection, nome: &str) -> Result<Autor, ErroRepositorio> {
    let linha = sqlx::query_as::<_, AutorLinha>(
        "INSERT INTO autores (nome) VALUES ($1) RETURNING id, nome",
    )
    .bind(nome)
    .fetch_one(&mut *conexao)
    .await?;

    Ok(linha.into())
}

/// Busca um autor pelo identificador.
pub async fn buscar(conexao: &mut PgConnection, id: i64) -> Result<Option<Autor>, ErroRepositorio> {
    let linha = sqlx::query_as::<_, AutorLinha>("SELECT id, nome FROM autores WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *conexao)
        .await?;

    Ok(linha.map(Autor::from))
}

/// Lista autores em ordem de identificador.
pub async fn listar(
    conexao: &mut PgConnection,
    limite: i64,
    offset: i64,
) -> Result<Vec<Autor>, ErroRepositorio> {
    let linhas = sqlx::query_as::<_, AutorLinha>(
        "SELECT id, nome FROM autores ORDER BY id LIMIT $1 OFFSET $2",
    )
    .bind(limite)
    .bind(offset)
    .fetch_all(&mut *conexao)
    .await?;

    Ok(linhas.into_iter().map(Autor::from).collect())
}

/// Remove um autor e informa se alguma linha foi apagada.
pub async fn remover(conexao: &mut PgConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let resultado = sqlx::query("DELETE FROM autores WHERE id = $1")
        .bind(id)
        .execute(&mut *conexao)
        .await?;

    Ok(resultado.rows_affected() > 0)
}

/// Verifica se o autor possui livros cadastrados.
pub async fn possui_livros(conexao: &mut PgConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let existe: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE autor_id = $1)")
            .bind(id)
            .fetch_one(&mut *conexao)
            .await?;

    Ok(existe)
}

/// Verifica se o autor existe.
pub async fn existe(conexao: &mut PgConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let existe: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM autores WHERE id = $1)")
        .bind(id)
        .fetch_one(&mut *conexao)
        .await?;

    Ok(existe)
}
