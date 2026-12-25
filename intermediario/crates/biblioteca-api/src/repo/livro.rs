//! SQL e mapeamento de linhas de livros.

use biblioteca_core::autor::AutorId;
use biblioteca_core::livro::{AtualizarLivro, Livro, LivroId, NovoLivro};
use sqlx::{FromRow, PgConnection, QueryBuilder};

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
    ano: i32,
    autor_id: i64,
    disponivel: bool,
}

impl From<LivroLinha> for Livro {
    fn from(linha: LivroLinha) -> Self {
        Self {
            id: LivroId::novo(linha.id),
            titulo: linha.titulo,
            isbn: linha.isbn,
            ano: linha.ano,
            autor_id: AutorId::novo(linha.autor_id),
            disponivel: linha.disponivel,
        }
    }
}

/// Expressão SQL que calcula `disponivel` pela ausência de empréstimo ativo.
const DISPONIVEL: &str = "NOT EXISTS (SELECT 1 FROM emprestimos e \
     WHERE e.livro_id = l.id AND e.devolvido_em IS NULL)";

/// Insere um livro e devolve o identificador gerado.
pub async fn criar(
    conexao: &mut PgConnection,
    novo: &NovoLivro,
) -> Result<LivroId, ErroRepositorio> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO livros (titulo, isbn, ano, autor_id) VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(novo.titulo())
    .bind(novo.isbn())
    .bind(novo.ano())
    .bind(novo.autor_id().valor())
    .fetch_one(&mut *conexao)
    .await?;

    Ok(LivroId::novo(id))
}

/// Insere um lote de livros em uma única transação, ignorando ISBNs que já
/// existem. Devolve os ISBNs efetivamente inseridos.
pub async fn criar_lote(
    conexao: &mut PgConnection,
    livros: &[NovoLivro],
) -> Result<Vec<String>, ErroRepositorio> {
    const TAMANHO_LOTE: usize = 500;
    let mut inseridos = Vec::new();

    for lote in livros.chunks(TAMANHO_LOTE) {
        let mut construtor: QueryBuilder<sqlx::Postgres> =
            QueryBuilder::new("INSERT INTO livros (titulo, isbn, ano, autor_id) ");

        construtor.push_values(lote, |mut linha, livro| {
            linha
                .push_bind(livro.titulo())
                .push_bind(livro.isbn())
                .push_bind(livro.ano())
                .push_bind(livro.autor_id().valor());
        });
        construtor.push(" ON CONFLICT (isbn) DO NOTHING RETURNING isbn");

        let isbns = construtor
            .build_query_scalar::<String>()
            .fetch_all(&mut *conexao)
            .await?;
        inseridos.extend(isbns);
    }

    Ok(inseridos)
}

/// Busca um livro pelo identificador, já com a disponibilidade calculada.
pub async fn buscar(conexao: &mut PgConnection, id: i64) -> Result<Option<Livro>, ErroRepositorio> {
    let sql = format!(
        "SELECT l.id, l.titulo, l.isbn, l.ano, l.autor_id, {DISPONIVEL} AS disponivel \
         FROM livros l WHERE l.id = $1"
    );
    let linha = sqlx::query_as::<_, LivroLinha>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(&mut *conexao)
        .await?;

    Ok(linha.map(Livro::from))
}

/// Lista livros aplicando filtros opcionais.
pub async fn listar(
    conexao: &mut PgConnection,
    filtros: &Filtros,
) -> Result<Vec<Livro>, ErroRepositorio> {
    let mut construtor: QueryBuilder<sqlx::Postgres> = QueryBuilder::new(format!(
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
            .push(" AND (l.titulo ILIKE ")
            .push_bind(padrao.clone())
            .push(" ESCAPE '\\' OR l.isbn ILIKE ")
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

    Ok(linhas.into_iter().map(Livro::from).collect())
}

/// Substitui um livro existente e informa se alguma linha foi alterada.
pub async fn atualizar(
    conexao: &mut PgConnection,
    id: i64,
    livro: &AtualizarLivro,
) -> Result<bool, ErroRepositorio> {
    let resultado = sqlx::query(
        "UPDATE livros SET titulo = $1, isbn = $2, ano = $3, autor_id = $4 WHERE id = $5",
    )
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
pub async fn remover(conexao: &mut PgConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let resultado = sqlx::query("DELETE FROM livros WHERE id = $1")
        .bind(id)
        .execute(&mut *conexao)
        .await?;

    Ok(resultado.rows_affected() > 0)
}

/// Verifica se o livro existe.
pub async fn existe(conexao: &mut PgConnection, id: i64) -> Result<bool, ErroRepositorio> {
    let existe: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE id = $1)")
        .bind(id)
        .fetch_one(&mut *conexao)
        .await?;

    Ok(existe)
}

/// Verifica se o livro possui qualquer empréstimo.
pub async fn possui_emprestimos(
    conexao: &mut PgConnection,
    id: i64,
) -> Result<bool, ErroRepositorio> {
    let existe: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM emprestimos WHERE livro_id = $1)")
            .bind(id)
            .fetch_one(&mut *conexao)
            .await?;

    Ok(existe)
}

/// Verifica se o ISBN já está em uso, ignorando o livro informado.
pub async fn isbn_em_uso(
    conexao: &mut PgConnection,
    isbn: &str,
    ignorar_id: Option<i64>,
) -> Result<bool, ErroRepositorio> {
    let existe: bool = match ignorar_id {
        Some(id) => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE isbn = $1 AND id <> $2)")
                .bind(isbn)
                .bind(id)
                .fetch_one(&mut *conexao)
                .await?
        }
        None => {
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM livros WHERE isbn = $1)")
                .bind(isbn)
                .fetch_one(&mut *conexao)
                .await?
        }
    };

    Ok(existe)
}

/// Devolve os ISBNs informados que já existem no acervo.
pub async fn isbns_existentes(
    conexao: &mut PgConnection,
    isbns: &[String],
) -> Result<Vec<String>, ErroRepositorio> {
    let existentes = sqlx::query_scalar("SELECT isbn FROM livros WHERE isbn = ANY($1)")
        .bind(isbns)
        .fetch_all(&mut *conexao)
        .await?;
    Ok(existentes)
}

/// Escapa curingas do `LIKE` para que a busca seja literal.
fn escapar_like(termo: &str) -> String {
    termo
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
