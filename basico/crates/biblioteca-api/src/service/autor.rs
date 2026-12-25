//! Regras de negócio de autores.

use biblioteca_core::autor::{Autor, AutorId, NovoAutor};
use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};

use super::{ErroServico, Paginacao, Servico};
use crate::repo::autor as repo;

impl Servico {
    /// Cria um autor já validado pelo domínio.
    pub async fn criar_autor(&self, novo: NovoAutor) -> Result<Autor, ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        let autor = repo::criar(&mut conexao, novo.nome()).await?;

        Ok(autor)
    }

    /// Lista autores com paginação.
    pub async fn listar_autores(&self, paginacao: Paginacao) -> Result<Vec<Autor>, ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        let autores = repo::listar(&mut conexao, paginacao.limite, paginacao.offset).await?;

        Ok(autores)
    }

    /// Busca um autor ou devolve 404.
    pub async fn buscar_autor(&self, id: AutorId) -> Result<Autor, ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        let autor = repo::buscar(&mut conexao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Autor, id.valor()))?;

        Ok(autor)
    }

    /// Remove um autor que não possua livros.
    pub async fn remover_autor(&self, id: AutorId) -> Result<(), ErroServico> {
        let mut conexao = self.pool.acquire().await?;
        repo::buscar(&mut conexao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Autor, id.valor()))?;

        if repo::possui_livros(&mut conexao, id.valor()).await? {
            return Err(ErroDominio::conflito(Conflito::AutorComLivros).into());
        }
        drop(conexao);

        let mut transacao = self.pool.begin().await?;
        match repo::remover(&mut transacao, id.valor()).await {
            Ok(_) => {}
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(ErroDominio::conflito(Conflito::AutorComLivros).into());
            }
            Err(erro) => return Err(erro.into()),
        }
        transacao.commit().await?;

        Ok(())
    }
}
