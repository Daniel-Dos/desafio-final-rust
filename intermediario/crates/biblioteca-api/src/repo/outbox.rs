//! SQL do outbox transacional, da inbox idempotente e das notificações.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{FromRow, PgConnection};

use super::ErroRepositorio;

/// Evento pendente ou já publicado no outbox.
#[derive(Debug, Clone, FromRow)]
pub struct OutboxEvento {
    /// Identificador do evento (usado como `event_id` no broker).
    pub id: i64,
    /// Tipo do evento.
    pub tipo: String,
    /// Corpo JSON do evento.
    pub payload: Value,
    /// Correlação com a requisição original.
    pub correlation_id: String,
    /// Tentativas já realizadas.
    pub tentativas: i32,
}

/// Grava um evento no outbox e devolve o identificador gerado.
pub async fn inserir_evento(
    conexao: &mut PgConnection,
    agregado_tipo: &str,
    agregado_id: i64,
    tipo: &str,
    correlation_id: &str,
) -> Result<i64, ErroRepositorio> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO outbox_evento \
         (agregado_tipo, agregado_id, tipo, payload, correlation_id) \
         VALUES ($1, $2, $3, '{}'::jsonb, $4) RETURNING id",
    )
    .bind(agregado_tipo)
    .bind(agregado_id)
    .bind(tipo)
    .bind(correlation_id)
    .fetch_one(&mut *conexao)
    .await?;

    Ok(id)
}

/// Completa o payload JSON de um evento já inserido.
pub async fn atualizar_payload(
    conexao: &mut PgConnection,
    id: i64,
    payload: &Value,
) -> Result<(), ErroRepositorio> {
    sqlx::query("UPDATE outbox_evento SET payload = $1 WHERE id = $2")
        .bind(payload)
        .bind(id)
        .execute(&mut *conexao)
        .await?;
    Ok(())
}

/// Seleciona eventos pendentes com lock, evitando publicação duplicada entre
/// relays concorrentes.
pub async fn pendentes(
    conexao: &mut PgConnection,
    limite: i64,
) -> Result<Vec<OutboxEvento>, ErroRepositorio> {
    let eventos = sqlx::query_as::<_, OutboxEvento>(
        "SELECT id, tipo, payload, correlation_id, tentativas \
         FROM outbox_evento \
         WHERE publicado_em IS NULL AND proxima_tentativa_em <= now() \
         ORDER BY id LIMIT $1 \
         FOR UPDATE SKIP LOCKED",
    )
    .bind(limite)
    .fetch_all(&mut *conexao)
    .await?;

    Ok(eventos)
}

/// Marca o evento como publicado após a confirmação do broker.
pub async fn marcar_publicado(conexao: &mut PgConnection, id: i64) -> Result<(), ErroRepositorio> {
    sqlx::query("UPDATE outbox_evento SET publicado_em = now(), ultimo_erro = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *conexao)
        .await?;
    Ok(())
}

/// Registra falha de publicação e agenda nova tentativa com backoff.
pub async fn marcar_falha(
    conexao: &mut PgConnection,
    id: i64,
    erro: &str,
    atraso_segundos: i64,
) -> Result<(), ErroRepositorio> {
    sqlx::query(
        "UPDATE outbox_evento \
         SET tentativas = tentativas + 1, \
             ultimo_erro = $2, \
             proxima_tentativa_em = now() + make_interval(secs => $3) \
         WHERE id = $1",
    )
    .bind(id)
    .bind(erro)
    .bind(atraso_segundos as f64)
    .execute(&mut *conexao)
    .await?;
    Ok(())
}

/// Resolve o outbox para um destino em testes ou ferramentas.
pub async fn detalhar(
    conexao: &mut PgConnection,
    id: i64,
) -> Result<Option<OutboxEvento>, ErroRepositorio> {
    let evento = sqlx::query_as::<_, OutboxEvento>(
        "SELECT id, tipo, payload, correlation_id, tentativas FROM outbox_evento WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *conexao)
    .await?;
    Ok(evento)
}

/// Registra o evento na inbox; devolve `true` apenas na primeira vez.
pub async fn registrar_inbox(
    conexao: &mut PgConnection,
    evento_id: &str,
    tipo: &str,
) -> Result<bool, ErroRepositorio> {
    let id: Option<i64> = sqlx::query_scalar(
        "INSERT INTO inbox_evento (evento_id, tipo) VALUES ($1, $2) \
         ON CONFLICT (evento_id) DO NOTHING RETURNING id",
    )
    .bind(evento_id)
    .bind(tipo)
    .fetch_optional(&mut *conexao)
    .await?;

    Ok(id.is_some())
}

/// Insere a notificação derivada de um evento.
pub async fn inserir_notificacao(
    conexao: &mut PgConnection,
    evento_id: &str,
    emprestimo_id: i64,
    tipo: &str,
    leitor: &str,
    mensagem: &str,
) -> Result<(), ErroRepositorio> {
    sqlx::query(
        "INSERT INTO notificacoes (evento_id, emprestimo_id, tipo, leitor, mensagem) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(evento_id)
    .bind(emprestimo_id)
    .bind(tipo)
    .bind(leitor)
    .bind(mensagem)
    .execute(&mut *conexao)
    .await?;
    Ok(())
}

/// Linha da tabela `notificacoes`.
#[derive(Debug, Clone, FromRow)]
pub struct Notificacao {
    /// Identificador.
    pub id: i64,
    /// Evento que originou a notificação.
    pub evento_id: String,
    /// Empréstimo relacionado.
    pub emprestimo_id: i64,
    /// Tipo do evento.
    pub tipo: String,
    /// Leitor relacionado.
    pub leitor: String,
    /// Texto da notificação.
    pub mensagem: String,
    /// Momento da criação.
    pub criado_em: DateTime<Utc>,
}

/// Lista notificações de um empréstimo (usado em testes de integração).
pub async fn notificacoes_do_emprestimo(
    conexao: &mut PgConnection,
    emprestimo_id: i64,
) -> Result<Vec<Notificacao>, ErroRepositorio> {
    let linhas = sqlx::query_as::<_, Notificacao>(
        "SELECT id, evento_id, emprestimo_id, tipo, leitor, mensagem, criado_em \
         FROM notificacoes WHERE emprestimo_id = $1 ORDER BY id",
    )
    .bind(emprestimo_id)
    .fetch_all(&mut *conexao)
    .await?;
    Ok(linhas)
}
