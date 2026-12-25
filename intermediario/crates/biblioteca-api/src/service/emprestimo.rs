//! Regras de negócio de empréstimos, com outbox transacional.

use biblioteca_core::emprestimo::{Emprestimo, EmprestimoId, NovoEmprestimo, StatusEmprestimo};
use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};
use biblioteca_core::livro::LivroId;
use chrono::{DateTime, Utc};

use super::{ErroServico, Paginacao, Servico};
use crate::messaging::{EventoEmprestimo, TIPO_CRIADO, TIPO_DEVOLVIDO};
use crate::repo::auditoria;
use crate::repo::emprestimo::{self as repo, Filtros};
use crate::repo::livro as repo_livro;
use crate::repo::outbox;

impl Servico {
    /// Cria um empréstimo e grava o evento de outbox na mesma transação.
    ///
    /// A disponibilidade é checada na própria instrução SQL e o índice único
    /// parcial garante a regra mesmo com duas requisições concorrentes.
    pub async fn criar_emprestimo(
        &self,
        ator: &str,
        novo: NovoEmprestimo,
        correlation_id: &str,
    ) -> Result<Emprestimo, ErroServico> {
        let livro_id = novo.livro_id();
        let mut transacao = self.pool.begin().await?;

        let livro = match repo_livro::buscar(&mut transacao, livro_id.valor()).await? {
            Some(livro) => livro,
            None => {
                return Err(ErroDominio::nao_encontrado(Recurso::Livro, livro_id.valor()).into());
            }
        };

        let emprestado_em = Utc::now();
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

        let evento_id = outbox::inserir_evento(
            &mut transacao,
            "emprestimo",
            id.valor(),
            TIPO_CRIADO,
            correlation_id,
        )
        .await?;
        let evento = EventoEmprestimo {
            event_id: evento_id.to_string(),
            tipo: TIPO_CRIADO.to_owned(),
            emprestimo_id: id.valor(),
            livro_id: livro_id.valor(),
            livro_titulo: livro.titulo.clone(),
            leitor: novo.leitor().to_owned(),
            ocorrido_em: emprestado_em,
            correlation_id: correlation_id.to_owned(),
        };
        let payload =
            serde_json::to_value(&evento).map_err(|erro| ErroServico::Interno(erro.to_string()))?;
        outbox::atualizar_payload(&mut transacao, evento_id, &payload).await?;

        auditoria::registrar(
            &mut transacao,
            ator,
            "emprestar",
            &format!("emprestimo/{}", id.valor()),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;

        metrics::counter!("emprestimos_criados_total").increment(1);

        Ok(Emprestimo {
            id,
            livro_id,
            livro_titulo: livro.titulo,
            leitor: novo.leitor().to_owned(),
            emprestado_em,
            devolucao_prevista: novo.devolucao_prevista(),
            devolvido_em: None,
        })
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
        let mut transacao = self.pool.begin().await?;
        let emprestimos = repo::listar(&mut transacao, &filtros).await?;
        transacao.commit().await?;
        Ok(emprestimos)
    }

    /// Busca um empréstimo ou devolve 404.
    pub async fn buscar_emprestimo(&self, id: EmprestimoId) -> Result<Emprestimo, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let emprestimo = repo::buscar(&mut transacao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Emprestimo, id.valor()))?;
        transacao.commit().await?;
        Ok(emprestimo)
    }

    /// Registra a devolução de um empréstimo ativo e grava o evento no outbox.
    pub async fn devolver_emprestimo(
        &self,
        ator: &str,
        id: EmprestimoId,
        correlation_id: &str,
    ) -> Result<Emprestimo, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let atual = repo::buscar(&mut transacao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Emprestimo, id.valor()))?;
        if !atual.esta_ativo() {
            return Err(ErroDominio::conflito(Conflito::EmprestimoJaDevolvido).into());
        }

        let devolvido_em = Utc::now();
        let devolvido = repo::devolver(&mut transacao, id.valor(), devolvido_em).await?;
        if !devolvido {
            return Err(ErroDominio::conflito(Conflito::EmprestimoJaDevolvido).into());
        }

        let evento_id = outbox::inserir_evento(
            &mut transacao,
            "emprestimo",
            id.valor(),
            TIPO_DEVOLVIDO,
            correlation_id,
        )
        .await?;
        let evento = EventoEmprestimo {
            event_id: evento_id.to_string(),
            tipo: TIPO_DEVOLVIDO.to_owned(),
            emprestimo_id: id.valor(),
            livro_id: atual.livro_id.valor(),
            livro_titulo: atual.livro_titulo.clone(),
            leitor: atual.leitor.clone(),
            ocorrido_em: devolvido_em,
            correlation_id: correlation_id.to_owned(),
        };
        let payload =
            serde_json::to_value(&evento).map_err(|erro| ErroServico::Interno(erro.to_string()))?;
        outbox::atualizar_payload(&mut transacao, evento_id, &payload).await?;

        auditoria::registrar(
            &mut transacao,
            ator,
            "devolver",
            &format!("emprestimo/{}", id.valor()),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;

        metrics::counter!("emprestimos_devolvidos_total").increment(1);

        Ok(Emprestimo {
            devolvido_em: Some(devolvido_em),
            ..atual
        })
    }

    /// Momento atual em UTC (usado pelos handlers e testes).
    pub fn agora() -> DateTime<Utc> {
        Utc::now()
    }
}
