//! Regras de negócio de empréstimos.

use biblioteca_core::emprestimo::{Emprestimo, EmprestimoId, NovoEmprestimo, StatusEmprestimo};
use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};
use biblioteca_core::livro::LivroId;
use chrono::Utc;

use super::{ErroServico, Paginacao, Servico};
use crate::repo::emprestimo::{self as repo, Filtros};
use crate::repo::livro as repo_livro;

impl Servico {
    /// Cria um empréstimo se o livro estiver disponível.
    ///
    /// A validação de disponibilidade é feita na própria instrução SQL, dentro
    /// de uma transação curta; o índice único parcial garante a regra mesmo com
    /// duas requisições concorrentes.
    pub async fn criar_emprestimo(&self, novo: NovoEmprestimo) -> Result<Emprestimo, ErroServico> {
        let livro_id = novo.livro_id();

        let mut conexao = self.pool.acquire().await?;
        if !repo_livro::existe(&mut conexao, livro_id.valor()).await? {
            return Err(ErroDominio::nao_encontrado(Recurso::Livro, livro_id.valor()).into());
        }
        drop(conexao);

        let emprestado_em = Utc::now();
        let mut transacao = self.pool.begin().await?;
        let id = match repo::criar(&mut transacao, &novo, emprestado_em).await {
            Ok(Some(id)) => id,
            Ok(None) => {
                return Err(ErroDominio::conflito(Conflito::LivroIndisponivel).into());
            }
            Err(erro) if erro.eh_violacao_unica() => {
                return Err(ErroDominio::conflito(Conflito::LivroIndisponivel).into());
            }
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(ErroDominio::nao_encontrado(Recurso::Livro, livro_id.valor()).into());
            }
            Err(erro) => return Err(erro.into()),
        };
        transacao.commit().await?;

        self.buscar_emprestimo(id).await
    }

    /// Lista empréstimos filtrando por status e livro.
    pub async fn listar_emprestimos(
        &self,
        status: Option<StatusEmprestimo>,
        livro_id: Option<LivroId>,
        paginacao: Paginacao,
    ) -> Result<Vec<Emprestimo>, ErroServico> {
        let filtros = Filtros {
            status,
            livro_id: livro_id.map(LivroId::valor),
            limite: paginacao.limite,
            offset: paginacao.offset,
        };

        let mut conexao = self.pool.acquire().await?;
        let emprestimos = repo::listar(&mut conexao, &filtros).await?;

        Ok(emprestimos)
    }

    /// Busca um empréstimo ou devolve 404.
    pub async fn buscar_emprestimo(&self, id: EmprestimoId) -> Result<Emprestimo, ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        let emprestimo = repo::buscar(&mut conexao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Emprestimo, id.valor()))?;

        Ok(emprestimo)
    }

    /// Registra a devolução de um empréstimo ativo.
    pub async fn devolver_emprestimo(&self, id: EmprestimoId) -> Result<Emprestimo, ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        let atual = repo::buscar(&mut conexao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Emprestimo, id.valor()))?;
        if !atual.esta_ativo() {
            return Err(ErroDominio::conflito(Conflito::EmprestimoJaDevolvido).into());
        }
        drop(conexao);

        let mut transacao = self.pool.begin().await?;
        let devolvido = repo::devolver(&mut transacao, id.valor(), Utc::now()).await?;
        if !devolvido {
            return Err(ErroDominio::conflito(Conflito::EmprestimoJaDevolvido).into());
        }
        transacao.commit().await?;

        self.buscar_emprestimo(id).await
    }
}
