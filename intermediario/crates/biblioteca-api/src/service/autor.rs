//! Regras de negócio de autores.

use biblioteca_core::autor::{Autor, AutorId, NovoAutor};
use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};

use super::{ErroServico, Paginacao, Servico};
use crate::repo::auditoria;
use crate::repo::autor as repo;

impl Servico {
    /// Cria um autor já validado pelo domínio.
    pub async fn criar_autor(&self, ator: &str, novo: NovoAutor) -> Result<Autor, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let autor = repo::criar(&mut transacao, novo.nome()).await?;
        auditoria::registrar(
            &mut transacao,
            ator,
            "criar",
            &format!("autor/{}", autor.id.valor()),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;
        Ok(autor)
    }

    /// Lista autores com paginação.
    pub async fn listar_autores(&self, paginacao: Paginacao) -> Result<Vec<Autor>, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let autores = repo::listar(&mut transacao, paginacao.limite, paginacao.offset).await?;
        transacao.commit().await?;
        Ok(autores)
    }

    /// Busca um autor ou devolve 404.
    pub async fn buscar_autor(&self, id: AutorId) -> Result<Autor, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let autor = repo::buscar(&mut transacao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Autor, id.valor()))?;
        transacao.commit().await?;
        Ok(autor)
    }

    /// Remove um autor que não possua livros.
    pub async fn remover_autor(&self, ator: &str, id: AutorId) -> Result<(), ErroServico> {
        let mut transacao = self.pool.begin().await?;
        repo::buscar(&mut transacao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Autor, id.valor()))?;
        if repo::possui_livros(&mut transacao, id.valor()).await? {
            return Err(ErroDominio::conflito(Conflito::AutorComLivros).into());
        }
        match repo::remover(&mut transacao, id.valor()).await {
            Ok(_) => {}
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(ErroDominio::conflito(Conflito::AutorComLivros).into());
            }
            Err(erro) => return Err(erro.into()),
        }
        auditoria::registrar(
            &mut transacao,
            ator,
            "remover",
            &format!("autor/{id}"),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;
        Ok(())
    }
}
