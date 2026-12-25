//! Regras de negócio de livros e importação em lote.

use std::collections::HashSet;

use biblioteca_core::autor::AutorId;
use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};
use biblioteca_core::livro::{AtualizarLivro, Livro, LivroId, NovoLivro};
use chrono::{Datelike, Utc};

use super::{ErroServico, Paginacao, Servico, autor_inexistente};
use crate::dto::importacao::{ErroImportacaoResponse, ImportacaoResponse};
use crate::repo::auditoria;
use crate::repo::autor as repo_autor;
use crate::repo::livro::{self as repo, Filtros};

impl Servico {
    /// Cria um livro validando autor e unicidade de ISBN.
    pub async fn criar_livro(&self, ator: &str, novo: NovoLivro) -> Result<Livro, ErroServico> {
        let autor_id = novo.autor_id();
        let mut transacao = self.pool.begin().await?;
        if !repo_autor::existe(&mut transacao, autor_id.valor()).await? {
            return Err(autor_inexistente(autor_id.valor()));
        }
        if repo::isbn_em_uso(&mut transacao, novo.isbn(), None).await? {
            return Err(ErroDominio::conflito(Conflito::IsbnDuplicado).into());
        }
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
        auditoria::registrar(
            &mut transacao,
            ator,
            "criar",
            &format!("livro/{}", id.valor()),
            "sucesso",
        )
        .await?;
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
        let mut transacao = self.pool.begin().await?;
        let livros = repo::listar(&mut transacao, &filtros).await?;
        transacao.commit().await?;
        Ok(livros)
    }

    /// Busca um livro ou devolve 404.
    pub async fn buscar_livro(&self, id: LivroId) -> Result<Livro, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let livro = repo::buscar(&mut transacao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Livro, id.valor()))?;
        transacao.commit().await?;
        Ok(livro)
    }

    /// Substitui os dados de um livro existente.
    pub async fn atualizar_livro(
        &self,
        ator: &str,
        id: LivroId,
        dados: AtualizarLivro,
    ) -> Result<Livro, ErroServico> {
        let autor_id = dados.autor_id();
        let mut transacao = self.pool.begin().await?;
        if !repo::existe(&mut transacao, id.valor()).await? {
            return Err(ErroDominio::nao_encontrado(Recurso::Livro, id.valor()).into());
        }
        if !repo_autor::existe(&mut transacao, autor_id.valor()).await? {
            return Err(autor_inexistente(autor_id.valor()));
        }
        if repo::isbn_em_uso(&mut transacao, dados.isbn(), Some(id.valor())).await? {
            return Err(ErroDominio::conflito(Conflito::IsbnDuplicado).into());
        }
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
        auditoria::registrar(
            &mut transacao,
            ator,
            "atualizar",
            &format!("livro/{id}"),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;
        self.buscar_livro(id).await
    }

    /// Remove um livro sem empréstimos no histórico.
    pub async fn remover_livro(&self, ator: &str, id: LivroId) -> Result<(), ErroServico> {
        let mut transacao = self.pool.begin().await?;
        if !repo::existe(&mut transacao, id.valor()).await? {
            return Err(ErroDominio::nao_encontrado(Recurso::Livro, id.valor()).into());
        }
        if repo::possui_emprestimos(&mut transacao, id.valor()).await? {
            return Err(ErroDominio::conflito(Conflito::LivroComEmprestimos).into());
        }
        match repo::remover(&mut transacao, id.valor()).await {
            Ok(_) => {}
            Err(erro) if erro.eh_violacao_estrangeira() => {
                return Err(ErroDominio::conflito(Conflito::LivroComEmprestimos).into());
            }
            Err(erro) => return Err(erro.into()),
        }
        auditoria::registrar(
            &mut transacao,
            ator,
            "remover",
            &format!("livro/{id}"),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;
        Ok(())
    }

    /// Importa livros de um CSV e devolve o relatório do lote.
    pub async fn importar_livros(
        &self,
        ator: &str,
        conteudo: &str,
    ) -> Result<ImportacaoResponse, ErroServico> {
        let ano_atual = Utc::now().year();
        // Parse e validação são CPU-bound (e usam rayon): ficam fora do
        // runtime async para não bloquear workers do Tokio.
        let conteudo = conteudo.to_owned();
        let lote =
            tokio::task::spawn_blocking(move || crate::import::analisar_lote(&conteudo, ano_atual))
                .await
                .map_err(|erro| ErroServico::Interno(erro.to_string()))?
                .map_err(ErroServico::RequisicaoInvalida)?;

        let isbns: Vec<String> = lote
            .aceitos
            .iter()
            .map(|(_, livro)| livro.isbn().to_owned())
            .collect();

        let mut transacao = self.pool.begin().await?;
        let existentes = repo::isbns_existentes(&mut transacao, &isbns).await?;
        let existentes: HashSet<String> = existentes.into_iter().collect();

        let mut erros = lote.erros;
        let mut candidatos = Vec::new();
        for (linha, livro) in lote.aceitos {
            if existentes.contains(livro.isbn()) {
                erros.push(ErroImportacaoResponse {
                    linha,
                    motivo: "isbn: já cadastrado".to_owned(),
                });
            } else {
                candidatos.push((linha, livro));
            }
        }

        let livros: Vec<NovoLivro> = candidatos.iter().map(|(_, livro)| livro.clone()).collect();
        let inseridos = if livros.is_empty() {
            Vec::new()
        } else {
            repo::criar_lote(&mut transacao, &livros).await?
        };
        let inseridos: HashSet<String> = inseridos.into_iter().collect();
        let mut importados = 0usize;
        for (linha, livro) in candidatos {
            if inseridos.contains(livro.isbn()) {
                importados += 1;
            } else {
                erros.push(ErroImportacaoResponse {
                    linha,
                    motivo: "isbn: já cadastrado".to_owned(),
                });
            }
        }
        erros.sort_by_key(|erro| erro.linha);

        auditoria::registrar(
            &mut transacao,
            ator,
            "importar",
            "livro",
            &format!("importados={importados}"),
        )
        .await?;
        transacao.commit().await?;

        let rejeitados = lote.total_linhas - importados;
        Ok(ImportacaoResponse {
            importados,
            rejeitados,
            erros,
        })
    }
}
