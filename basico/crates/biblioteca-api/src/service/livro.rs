//! Regras de negócio de livros.

use biblioteca_core::autor::AutorId;
use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};
use biblioteca_core::livro::{AtualizarLivro, Livro, LivroId, NovoLivro};

use super::{ErroServico, Paginacao, Servico};
use crate::repo::autor as repo_autor;
use crate::repo::livro::{self as repo, Filtros};

impl Servico {
    /// Cria um livro validando autor e unicidade de ISBN.
    pub async fn criar_livro(&self, novo: NovoLivro) -> Result<Livro, ErroServico> {
        let autor_id = novo.autor_id();

        let mut conexao = self.pool.acquire().await?;
        if !repo_autor::existe(&mut conexao, autor_id.valor()).await? {
            return Err(autor_inexistente(autor_id.valor()));
        }
        if repo::isbn_em_uso(&mut conexao, novo.isbn(), None).await? {
            return Err(ErroDominio::conflito(Conflito::IsbnDuplicado).into());
        }
        drop(conexao);

        let mut transacao = self.pool.begin().await?;
        let id = match repo::criar(&mut transacao, &novo).await {
            Ok(id) => id,
            Err(erro) if erro.eh_violacao_unica() => {
                return Err(ErroDominio::conflito(Conflito::IsbnDuplicado).into());
            }
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(autor_inexistente(autor_id.valor()));
            }
            Err(erro) => return Err(erro.into()),
        };
        transacao.commit().await?;

        self.buscar_livro(id).await
    }

    /// Lista livros filtrando por autor, disponibilidade e termo.
    pub async fn listar_livros(
        &self,
        autor_id: Option<AutorId>,
        disponivel: Option<bool>,
        termo: Option<&str>,
        paginacao: Paginacao,
    ) -> Result<Vec<Livro>, ErroServico> {
        let filtros = Filtros {
            autor_id: autor_id.map(AutorId::valor),
            disponivel,
            termo: termo.map(str::to_owned),
            limite: paginacao.limite,
            offset: paginacao.offset,
        };

        let mut conexao = self.pool.acquire().await?;
        let livros = repo::listar(&mut conexao, &filtros).await?;

        Ok(livros)
    }

    /// Busca um livro ou devolve 404.
    pub async fn buscar_livro(&self, id: LivroId) -> Result<Livro, ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        let livro = repo::buscar(&mut conexao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Livro, id.valor()))?;

        Ok(livro)
    }

    /// Substitui os dados de um livro existente.
    pub async fn atualizar_livro(
        &self,
        id: LivroId,
        dados: AtualizarLivro,
    ) -> Result<Livro, ErroServico> {
        let autor_id = dados.autor_id();

        let mut conexao = self.pool.acquire().await?;
        if !repo::existe(&mut conexao, id.valor()).await? {
            return Err(ErroDominio::nao_encontrado(Recurso::Livro, id.valor()).into());
        }
        if !repo_autor::existe(&mut conexao, autor_id.valor()).await? {
            return Err(autor_inexistente(autor_id.valor()));
        }
        if repo::isbn_em_uso(&mut conexao, dados.isbn(), Some(id.valor())).await? {
            return Err(ErroDominio::conflito(Conflito::IsbnDuplicado).into());
        }
        drop(conexao);

        let mut transacao = self.pool.begin().await?;
        match repo::atualizar(&mut transacao, id.valor(), &dados).await {
            Ok(_) => {}
            Err(erro) if erro.eh_violacao_unica() => {
                return Err(ErroDominio::conflito(Conflito::IsbnDuplicado).into());
            }
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(autor_inexistente(autor_id.valor()));
            }
            Err(erro) => return Err(erro.into()),
        }
        transacao.commit().await?;

        self.buscar_livro(id).await
    }

    /// Remove um livro sem empréstimos no histórico.
    pub async fn remover_livro(&self, id: LivroId) -> Result<(), ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        if !repo::existe(&mut conexao, id.valor()).await? {
            return Err(ErroDominio::nao_encontrado(Recurso::Livro, id.valor()).into());
        }
        if repo::possui_emprestimos(&mut conexao, id.valor()).await? {
            return Err(ErroDominio::conflito(Conflito::LivroComEmprestimos).into());
        }
        drop(conexao);

        let mut transacao = self.pool.begin().await?;
        match repo::remover(&mut transacao, id.valor()).await {
            Ok(_) => {}
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(ErroDominio::conflito(Conflito::LivroComEmprestimos).into());
            }
            Err(erro) => return Err(erro.into()),
        }
        transacao.commit().await?;

        Ok(())
    }
}

/// `autorId` precisa existir: é violação de regra de negócio (422), não 404.
///
/// O status 404 fica reservado para o id do próprio livro no path; um autor
/// inexistente no corpo é um campo inválido e aparece em `errors`.
fn autor_inexistente(id: i64) -> ErroServico {
    ErroDominio::validacao("autorId", format!("autor {id} não encontrado")).into()
}
