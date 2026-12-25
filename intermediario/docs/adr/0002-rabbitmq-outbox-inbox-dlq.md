# ADR 0002 — RabbitMQ com outbox transacional, inbox e DLQ

- **Status**: aceito
- **Data**: 2026-12-18

## Contexto

Notificações de empréstimo/devolução não podem ser perdidas nem duplicadas se
o broker cair ou a mensagem for reentregue. Publicar direto no handler HTTP
cria risco de inconsistência entre o commit do banco e a publicação.

## Decisão

- Gravar o evento em `outbox_evento` **na mesma transação** do empréstimo.
- Relay em background lê lotes com `FOR UPDATE SKIP LOCKED`, publica no
  exchange durável `biblioteca.eventos` com publisher confirm e mensagem
  persistente e marca `publicado_em`. Falhas registram `tentativas` e backoff.
- Consumidor com ack manual registra `event_id` em `inbox_evento` (`UNIQUE`) e
  cria a notificação na mesma transação; duplicatas são reconhecidas e
  confirmadas sem nova notificação.
- Erro permanente ou três falhas transitórias usam `nack(requeue=false)` e a
  fila encaminha para `biblioteca.eventos.dlq` via `biblioteca.dlx`.
- `lapin 4.13` como cliente AMQP, com reconexão e `CancellationToken`.

## Consequências

**Positivas**

- Entrega pelo menos uma vez é segura: o efeito é idempotente pelo inbox.
- Falha do broker não derruba a API nem perde o evento.
- DLQ preserva mensagens problemáticas para inspeção.

**Negativas**

- Há latência até o próximo ciclo do relay (`OUTBOX_INTERVALO_MS`, padrão
  500 ms) — aceitável para notificações.
- Exige RabbitMQ no ambiente e nos testes.

## Alternativas descartadas

- **Publicação direta no handler**: perde evento se o broker falhar após o
  commit.
- **SQS/Floci**: suportado como extra opcional documentado, mas RabbitMQ é o
  serviço usado no compose e no CI da trilha.
