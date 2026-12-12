//! SQL e mapeamento de linhas de livros.

use biblioteca_core::autor::AutorId;
use biblioteca_core::livro::{AtualizarLivro, Livro, LivroId, NovoLivro};
use sqlx::{FromRow, QueryBuilder, Sqlite, SqliteConnection};

use super::ErroRepositorio;

/// Filtros da listagem de livros.
#[derive(Debug, Clone, Default)]
pub struct Filtros {
    /// Restringe a um autor.
    pub autor_id: Option<i64>,
    /// Restringe por disponibilidade.
    pub disponivel: Option<bool>,
    /// Busca por título ou ISBN.
    pub termo: Option<String>,
    /// Quantidade máxima de itens.
    pub limite: i64,
    /// Quantidade de itens ignorada.
    pub offset: i64,
}

/// Linha da tabela `livros` com a disponibilidade calculada.
#[derive(Debug, FromRow)]
struct LivroLinha {
    id: i64,
    titulo: String,
    isbn: String,
    ano: i64,
    autor_id: i64,
    disponivel: i64,
}

impl TryFrom<LivroLinha> for Livro {
    type Error = ErroRepositorio;

    fn try_from(linha: LivroLinha) -> Result<Self, Self::Error> {
        // O ano é validado no core, mas um banco editado à mão não pode virar
        // `0` silenciosamente: devolvemos erro de repositório e 500 no cliente.
        let ano = i32::try_from(linha.ano).map_err(|_| ErroRepositorio::Ano(linha.ano))?;

        Ok(Self {
            id: LivroId::novo(linha.id),
            titulo: linha.titulo,
            isbn: linha.isbn,
            ano,
            autor_id: AutorId::novo(linha.autor_id),
            disponivel: linha.disponivel != 0,
        })
    }
}

/// Expressão SQL que calcula `disponivel` pela ausência de empréstimo ativo.
const DISPONIVEL: &str = "NOT EXISTS (SELECT 1 FROM emprestimos e \
     WHERE e.livro_id = l.id AND e.devolvido_em IS NULL)";

/// Insere um livro e devolve o identificador gerado.
pub async fn criar(
    conexao: &mut SqliteConnection,
    novo: &NovoLivro,
) -> Result<LivroId, ErroRepositorio> {
    let resultado =
        sqlx::query("INSERT INTO livros (titulo, isbn, ano, autor_id) VALUES (?, ?, ?, ?)")
            .bind(novo.titulo())
            .bind(novo.isbn())
            .bind(novo.ano())
            .bind(novo.autor_id().valor())
            .execute(&mut *conexao)
            .await?;

    Ok(LivroId::novo(resultado.last_insert_rowid()))
}

/// Busca um livro pelo identificador, já com a disponibilidade calculada.
pub async fn buscar(
    conexao: &mut SqliteConnection,
    id: i64,
) -> Result<Option<Livro>, ErroRepositorio> {
    let linha = sqlx::query_as::<_, LivroLinha>(
        "SELECT l.id, l.titulo, l.isbn, l.ano, l.autor_id, \
         NOT EXISTS (SELECT 1 FROM emprestimos e \
             WHERE e.livro_id = l.id AND e.devolvido_em IS NULL) AS disponivel \
         FROM livros l WHERE l.id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conexao)
    .await?;

    linha.map(Livro::try_from).transpose()
}

/// Lista livros aplicando filtros opcionais.
pub async fn listar(
    conexao: &mut SqliteConnection,
    filtros: &Filtros,
) -> Result<Vec<Livro>, ErroRepositorio> {
    let mut construtor: QueryBuilder<Sqlite> = QueryBuilder::new(format!(
        "SELECT l.id, l.titulo, l.isbn, l.ano, l.autor_id, {DISPONIVEL} AS disponivel \
         FROM livros l WHERE 1 = 1"
    ));

    if let Some(autor_id) = filtros.autor_id {
        construtor.push(" AND l.autor_id = ").push_bind(autor_id);
    }

    match filtros.disponivel {
        Some(true) => {
            construtor.push(" AND ").push(DISPONIVEL);
        }
        Some(false) => {
            construtor.push(
                " AND EXISTS (SELECT 1 FROM emprestimos e \
                       WHERE e.livro_id = l.id AND e.devolvido_em IS NULL)",
            );
        }
        None => {}
    }

    if let Some(termo) = filtros
        .termo
        .as_deref()
        .map(str::trim)
        .filter(|valor| !valor.is_empty())
    {
        let padrao = format!("%{}%", escapar_like(termo));
        construtor
            .push(" AND (l.titulo LIKE ")
            .push_bind(padrao.clone())
            .push(" ESCAPE '\\' OR l.isbn LIKE ")
            .push_bind(padrao)
            .push(" ESCAPE '\\')");
    }

    construtor
        .push(" ORDER BY l.id LIMIT ")
        .push_bind(filtros.limite)
        .push(" OFFSET ")
        .push_bind(filtros.offset);

    let linhas = construtor
        .build_query_as::<LivroLinha>()
        .fetch_all(&mut *conexao)
        .await?;

    linhas
        .into_iter()
        .map(Livro::try_from)
        .collect::<Result<Vec<_>, ErroRepositorio>>()
}

/// Substitui um livro existente e informa se alguma linha foi alterada.
pub async fn atualizar(
    conexao: &mut SqliteConnection,
    id: i64,
    livro: &AtualizarLivro,
) -> Result<bool, ErroRepositorio> {
    let resultado =
        sqlx::query("UPDATE livros SET titulo = ?, isbn = ?, ano = ?, autor_id = ? WHERE id = ?")
            .bind(livro.titulo())
            .bind(livro.isbn())
            .bind(livro.ano())
            .bind(livro.autor_id().valor())
            .bind(id)
            .execute(&mut *conexao)
            .await?;

    Ok(resultado.rows_affected() > 0)
}

/// Remove um livro e informa se alguma linha foi apagada.
pub async fn remover(conexao: &mut SqliteConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let resultado = sqlx::query("DELETE FROM livros WHERE id = ?")
        .bind(id)
        .execute(&mut *conexao)
        .await?;

    Ok(resultado.rows_affected() > 0)
}

/// Verifica se o livro existe.
pub async fn existe(conexao: &mut SqliteConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let existe: i64 = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE id = ?)")
        .bind(id)
        .fetch_one(&mut *conexao)
        .await?;

    Ok(existe != 0)
}

/// Verifica se o livro possui qualquer empréstimo.
pub async fn possui_emprestimos(
    conexao: &mut SqliteConnection,
    id: i64,
) -> Result<bool, ErroRepositorio> {
    let existe: i64 =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM emprestimos WHERE livro_id = ?)")
            .bind(id)
            .fetch_one(&mut *conexao)
            .await?;

    Ok(existe != 0)
}

/// Verifica se o ISBN já está em uso, ignorando o livro informado.
pub async fn isbn_em_uso(
    conexao: &mut SqliteConnection,
    isbn: &str,
    ignorar_id: Option<i64>,
) -> Result<bool, ErroRepositorio> {
    let existe: i64 = match ignorar_id {
        Some(id) => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE isbn = ? AND id <> ?)")
                .bind(isbn)
                .bind(id)
                .fetch_one(&mut *conexao)
                .await?
        }
        None => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE isbn = ?)")
                .bind(isbn)
                .fetch_one(&mut *conexao)
                .await?
        }
    };

    Ok(existe != 0)
}

/// Escapa curingas do `LIKE` para que a busca seja literal.
fn escapar_like(termo: &str) -> String {
    termo
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
