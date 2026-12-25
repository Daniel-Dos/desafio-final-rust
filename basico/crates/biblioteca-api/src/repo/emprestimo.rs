//! SQL e mapeamento de linhas de empréstimos.

use biblioteca_core::emprestimo::{Emprestimo, EmprestimoId, NovoEmprestimo, StatusEmprestimo};
use biblioteca_core::livro::LivroId;
use chrono::{DateTime, Utc};
use sqlx::{FromRow, QueryBuilder, Sqlite, SqliteConnection};

use super::{ErroRepositorio, data_de_texto, data_para_texto};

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
    emprestado_em: String,
    devolucao_prevista: String,
    devolvido_em: Option<String>,
}

impl TryFrom<EmprestimoLinha> for Emprestimo {
    type Error = ErroRepositorio;

    fn try_from(linha: EmprestimoLinha) -> Result<Self, Self::Error> {
        Ok(Self {
            id: EmprestimoId::novo(linha.id),
            livro_id: LivroId::novo(linha.livro_id),
            livro_titulo: linha.livro_titulo,
            leitor: linha.leitor,
            emprestado_em: data_de_texto(&linha.emprestado_em)?,
            devolucao_prevista: data_de_texto(&linha.devolucao_prevista)?,
            devolvido_em: linha
                .devolvido_em
                .as_deref()
                .map(data_de_texto)
                .transpose()?,
        })
    }
}

/// Insere um empréstimo apenas se o livro não tiver outro empréstimo ativo.
///
/// A checagem e a escrita acontecem na mesma instrução, o que torna a operação
/// atômica mesmo com requisições concorrentes. O índice único parcial
/// `idx_emprestimo_ativo` é a garantia final.
pub async fn criar(
    conexao: &mut SqliteConnection,
    novo: &NovoEmprestimo,
    emprestado_em: DateTime<Utc>,
) -> Result<Option<EmprestimoId>, ErroRepositorio> {
    let resultado = sqlx::query(
        "INSERT INTO emprestimos (livro_id, leitor, emprestado_em, devolucao_prevista) \
         SELECT ?, ?, ?, ? \
         WHERE NOT EXISTS ( \
             SELECT 1 FROM emprestimos WHERE livro_id = ? AND devolvido_em IS NULL \
         )",
    )
    .bind(novo.livro_id().valor())
    .bind(novo.leitor())
    .bind(data_para_texto(emprestado_em))
    .bind(data_para_texto(novo.devolucao_prevista()))
    .bind(novo.livro_id().valor())
    .execute(&mut *conexao)
    .await?;

    if resultado.rows_affected() == 0 {
        return Ok(None);
    }

    Ok(Some(EmprestimoId::novo(resultado.last_insert_rowid())))
}

/// Busca um empréstimo pelo identificador.
pub async fn buscar(
    conexao: &mut SqliteConnection,
    id: i64,
) -> Result<Option<Emprestimo>, ErroRepositorio> {
    let sql = format!("{COLUNAS} WHERE e.id = ?");
    let linha = sqlx::query_as::<_, EmprestimoLinha>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(&mut *conexao)
        .await?;

    match linha {
        Some(linha) => Ok(Some(Emprestimo::try_from(linha)?)),
        None => Ok(None),
    }
}

/// Lista empréstimos aplicando filtros opcionais.
pub async fn listar(
    conexao: &mut SqliteConnection,
    filtros: &Filtros,
) -> Result<Vec<Emprestimo>, ErroRepositorio> {
    let mut construtor: QueryBuilder<Sqlite> = QueryBuilder::new(format!("{COLUNAS} WHERE 1 = 1"));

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

    linhas
        .into_iter()
        .map(Emprestimo::try_from)
        .collect::<Result<Vec<_>, ErroRepositorio>>()
}

/// Marca um empréstimo ativo como devolvido e informa se houve alteração.
pub async fn devolver(
    conexao: &mut SqliteConnection,
    id: i64,
    devolvido_em: DateTime<Utc>,
) -> Result<bool, ErroRepositorio> {
    let resultado = sqlx::query(
        "UPDATE emprestimos SET devolvido_em = ? WHERE id = ? AND devolvido_em IS NULL",
    )
    .bind(data_para_texto(devolvido_em))
    .bind(id)
    .execute(&mut *conexao)
    .await?;

    Ok(resultado.rows_affected() > 0)
}

/// Verifica se o livro possui empréstimo ativo.
pub async fn possui_ativo(
    conexao: &mut SqliteConnection,
    livro_id: i64,
) -> Result<bool, ErroRepositorio> {
    let existe: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM emprestimos WHERE livro_id = ? AND devolvido_em IS NULL)",
    )
    .bind(livro_id)
    .fetch_one(&mut *conexao)
    .await?;

    Ok(existe != 0)
}
