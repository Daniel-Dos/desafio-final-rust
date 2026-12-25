//! Regras de negócio de usuários e login.

use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};
use biblioteca_core::usuario::{NovoUsuario, Papel, Usuario, UsuarioId};

use super::{ErroServico, Paginacao, Servico};
use crate::repo::auditoria;
use crate::repo::usuario as repo;

impl Servico {
    /// Cria um usuário com hash Argon2id e registra auditoria.
    pub async fn criar_usuario(
        &self,
        ator: &str,
        novo: NovoUsuario,
    ) -> Result<Usuario, ErroServico> {
        let senha = novo.senha().to_owned();
        let hash = tokio::task::spawn_blocking(move || crate::auth::gerar_hash(&senha))
            .await
            .map_err(|erro| ErroServico::Interno(erro.to_string()))?
            .map_err(|erro| ErroServico::Interno(format!("{erro:?}")))?;

        let mut transacao = self.pool.begin().await?;
        let usuario = match repo::criar(&mut transacao, novo.usuario(), &hash, novo.papel()).await {
            Ok(usuario) => usuario,
            Err(erro) if erro.eh_violacao_unica() => {
                return Err(ErroDominio::conflito(Conflito::UsuarioDuplicado).into());
            }
            Err(erro) => return Err(erro.into()),
        };
        auditoria::registrar(
            &mut transacao,
            ator,
            "criar",
            &format!("usuario/{}", usuario.id.valor()),
            "sucesso",
        )
        .await?;
        transacao.commit().await?;
        Ok(usuario)
    }

    /// Busca um usuário pelo identificador ou devolve 404.
    pub async fn buscar_usuario(&self, id: UsuarioId) -> Result<Usuario, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let usuario = repo::buscar(&mut transacao, id.valor())
            .await?
            .ok_or_else(|| ErroDominio::nao_encontrado(Recurso::Usuario, id.valor()))?;
        transacao.commit().await?;
        Ok(usuario)
    }

    /// Lista usuários com paginação.
    pub async fn listar_usuarios(&self, paginacao: Paginacao) -> Result<Vec<Usuario>, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let usuarios = repo::listar(&mut transacao, paginacao.limite, paginacao.offset).await?;
        transacao.commit().await?;
        Ok(usuarios)
    }

    /// Autentica um usuário e devolve login e papel, ou `None`.
    pub async fn autenticar(
        &self,
        usuario: &str,
        senha: &str,
    ) -> Result<Option<(String, Papel)>, ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let credencial = repo::buscar_credencial(&mut transacao, usuario).await?;
        transacao.commit().await?;

        let credencial_valida = credencial.as_ref().and_then(|credencial| {
            credencial.papel.parse::<Papel>().ok().map(|papel| {
                (
                    credencial.usuario.clone(),
                    papel,
                    credencial.senha_hash.clone(),
                )
            })
        });

        let (hash, senha_clone) = match credencial_valida.as_ref() {
            Some((_, _, hash)) => (hash.clone(), senha.to_owned()),
            None => (crate::auth::hash_falso().to_owned(), senha.to_owned()),
        };
        let valido =
            tokio::task::spawn_blocking(move || crate::auth::verificar_senha(&senha_clone, &hash))
                .await
                .unwrap_or(false);

        match (valido, credencial_valida) {
            (true, Some((usuario, papel, _))) => Ok(Some((usuario, papel))),
            _ => Ok(None),
        }
    }

    /// Garante o primeiro admin quando não há usuários cadastrados.
    pub async fn garantir_admin(
        &self,
        admin_usuario: Option<&str>,
        admin_senha: Option<&str>,
    ) -> Result<(), ErroServico> {
        let mut transacao = self.pool.begin().await?;
        let total = repo::contar(&mut transacao).await?;
        transacao.commit().await?;
        if total > 0 {
            return Ok(());
        }

        let (Some(usuario), Some(senha)) = (admin_usuario, admin_senha) else {
            tracing::warn!(
                "nenhum usuário cadastrado e ADMIN_USER/ADMIN_PASSWORD ausentes; bootstrap ignorado"
            );
            return Ok(());
        };

        let novo = NovoUsuario::novo(usuario, senha, Papel::Admin)?;
        self.criar_usuario("sistema", novo).await?;
        tracing::info!(usuario = %usuario, "admin inicial criado pelo bootstrap");
        Ok(())
    }
}
