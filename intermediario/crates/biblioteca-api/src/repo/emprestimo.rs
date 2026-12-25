//! SQL e mapeamento de linhas de empréstimos.

use biblioteca_core::emprestimo::{Emprestimo, EmprestimoId, NovoEmprestimo, StatusEmprestimo};
use biblioteca_core::livro::LivroId;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection, QueryBuilder};

use super::ErroRepositorio;

/// Colunas usadas em toda leitura de empréstimo.
const COLUNAS: &str = "SELECT e.id, e.livro_id, l.titulo AS livro_titulo, e.leitor, \
     e.emprestado_em, e.devolucao_prevista, e.devolvido_em \
     FROM emprestimos e JOIN livros l ON l.id = e.livro_id";

/// Filtros da listagem de empréstimos.
#[derive(Debug, Clone, Default)]
pub struct Filtros {
    /// Restringe por situação.
    pub status: Option<StatusEmprestimo>,
    /// Restringe a um livro.
    pub livro_id: Option<i64>,
    /// Quantidade máxima de itens.
    pub limite: i64,
    /// Quantidade de itens ignorada.
    pub offset: i64,
}

/// Linha da tabela `emprestimos` com o título do livro.
#[derive(Debug, FromRow)]
struct EmprestimoLinha {
    id: i64,
    livro_id: i64,
    livro_titulo: String,
    leitor: String,
    emprestado_em: DateTime<Utc>,
    devolucao_prevista: DateTime<Utc>,
    devolvido_em: Option<DateTime<Utc>>,
}

impl From<EmprestimoLinha> for Emprestimo {
    fn from(linha: EmprestimoLinha) -> Self {
        Self {
            id: EmprestimoId::novo(linha.id),
            livro_id: LivroId::novo(linha.livro_id),
            livro_titulo: linha.livro_titulo,
            leitor: linha.leitor,
            emprestado_em: linha.emprestado_em,
            devolucao_prevista: linha.devolucao_prevista,
            devolvido_em: linha.devolvido_em,
        }
    }
}

/// Insere um empréstimo apenas se o livro não tiver outro empréstimo ativo.
///
/// A checagem e a escrita acontecem na mesma instrução, o que torna a operação
/// atômica mesmo com requisições concorrentes. O índice único parcial
/// `idx_emprestimo_ativo` é a garantia final.
pub async fn criar(
    conexao: &mut PgConnection,
    novo: &NovoEmprestimo,
    emprestado_em: DateTime<Utc>,
) -> Result<Option<EmprestimoId>, ErroRepositorio> {
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO emprestimos (livro_id, leitor, emprestado_em, devolucao_prevista) \
         SELECT $1, $2, $3, $4 \
         WHERE NOT EXISTS ( \
             SELECT 1 FROM emprestimos WHERE livro_id = $1 AND devolvido_em IS NULL \
         ) \
         RETURNING id",
    )
    .bind(novo.livro_id().valor())
    .bind(novo.leitor())
    .bind(emprestado_em)
    .bind(novo.devolucao_prevista())
    .fetch_optional(&mut *conexao)
    .await?;

    Ok(id.map(EmprestimoId::novo))
}

/// Busca um empréstimo pelo identificador.
pub async fn buscar(
    conexao: &mut PgConnection,
    id: i64,
) -> Result<Option<Emprestimo>, ErroRepositorio> {
    let sql = format!("{COLUNAS} WHERE e.id = $1");
    let linha = sqlx::query_as::<_, EmprestimoLinha>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(&mut *conexao)
        .await?;

    Ok(linha.map(Emprestimo::from))
}

/// Lista empréstimos aplicando filtros opcionais.
pub async fn listar(
    conexao: &mut PgConnection,
    filtros: &Filtros,
) -> Result<Vec<Emprestimo>, ErroRepositorio> {
    let mut construtor: QueryBuilder<sqlx::Postgres> =
        QueryBuilder::new(format!("{COLUNAS} WHERE 1 = 1"));

    match filtros.status {
        Some(StatusEmprestimo::Ativo) => {
            construtor.push(" AND e.devolvido_em IS NULL");
        }
        Some(StatusEmprestimo::Devolvido) => {
            construtor.push(" AND e.devolvido_em IS NOT NULL");
        }
        None => {}
    }

    if let Some(livro_id) = filtros.livro_id {
        construtor.push(" AND e.livro_id = ").push_bind(livro_id);
    }

    construtor
        .push(" ORDER BY e.id LIMIT ")
        .push_bind(filtros.limite)
        .push(" OFFSET ")
        .push_bind(filtros.offset);

    let linhas = construtor
        .build_query_as::<EmprestimoLinha>()
        .fetch_all(&mut *conexao)
        .await?;

    Ok(linhas.into_iter().map(Emprestimo::from).collect())
}

/// Marca um empréstimo ativo como devolvido e informa se houve alteração.
pub async fn devolver(
    conexao: &mut PgConnection,
    id: i64,
    devolvido_em: DateTime<Utc>,
) -> Result<bool, ErroRepositorio> {
    let resultado = sqlx::query(
        "UPDATE emprestimos SET devolvido_em = $1 WHERE id = $2 AND devolvido_em IS NULL",
    )
    .bind(devolvido_em)
    .bind(id)
    .execute(&mut *conexao)
    .await?;

    Ok(resultado.rows_affected() > 0)
}
