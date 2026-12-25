//! Consulta da trilha de auditoria.

use super::{ErroServico, Paginacao, Servico};
use crate::repo::auditoria::{self as repo, RegistroAuditoria};

impl Servico {
    /// Lista a trilha de auditoria com paginação, mais recente primeiro.
    pub async fn listar_auditoria(
        &self,
        paginacao: Paginacao,
    ) -> Result<Vec<RegistroAuditoria>, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let registros = repo::listar(&mut transacao, paginacao.limite, paginacao.offset).await?;
        transacao.commit().await?;
        Ok(registros)
    }
}
