# Arquitetura — Biblioteca API intermediária

## Visão geral

O workspace tem dois crates:

- **`biblioteca-core`**: domínio puro (autores, livros, empréstimos, usuários,
  papéis, erros e validação com macros). Não depende de `axum`, `sqlx`, `tokio`
  nem `serde`.
- **`biblioteca-api`**: binário HTTP e biblioteca de suporte, com camadas
  `routes → service → repo`, DTOs, autenticação, mensageria e telemetria.

```mermaid
flowchart LR
    cliente([Cliente HTTP]) -->|Bearer JWT| rotas[routes + auth extractor]
    rotas --> servico[service: regras e transações]
    servico --> repo[repo: SQL sqlx]
    repo --> pg[(PostgreSQL 17)]
    servico -->|outbox na mesma transação| pg
    relay[relay do outbox] -->|FOR UPDATE SKIP LOCKED| pg
    relay -->|publisher confirm| rabbit[(RabbitMQ)]
    rabbit -->|basic_consume + ack manual| worker[consumidor idempotente]
    worker -->|inbox + notificação| pg
    rabbit -.->|nack requeue=false| dlq[(biblioteca.eventos.dlq)]
```

## Camadas e dependências

| Camada | Responsabilidade | Pode depender de |
| --- | --- | --- |
| `domain` (`biblioteca-core`) | invariantes, normalização, erros tipados, papéis e macros de validação | apenas `chrono`, `thiserror` |
| `dto` | tradução JSON/query ↔ domínio, `camelCase`, paginação | `serde`, `core` |
| `repo` | único lugar com SQL e mapeamento de linhas | `sqlx`, `core` |
| `service` | regras de negócio, transações, auditoria, outbox e hash de senha | `repo`, `core`, `auth`, `messaging` |
| `routes` | extração HTTP, autenticação/autorização e respostas | `service`, `dto`, `error` |
| `messaging` | topologia RabbitMQ, relay e consumidor | `sqlx`, `lapin`, `tokio-util` |
| `auth` | Argon2id, emissão/validação de JWT e extractor `Autenticado` | `jsonwebtoken`, `argon2` |
| `telemetry` | `tracing`, request id, middleware de métricas e shutdown | `tower-http`, `metrics` |

`main.rs` apenas compõe as peças: configuração, telemetria, pool + migrations,
bootstrap do admin, workers de mensageria, servidor HTTP e encerramento
gracioso.

## Modelo de dados

As migrations ficam em `crates/biblioteca-api/migrations/` e são embutidas no
binário (`sqlx::migrate!`):

- `autores`, `livros` (`isbn UNIQUE`, FK `autor_id` com `ON DELETE RESTRICT`),
  `emprestimos` (FKs com `RESTRICT` e índice único parcial
  `idx_emprestimo_ativo` em `livro_id WHERE devolvido_em IS NULL`);
- `usuarios` com `papel` restrito por `CHECK` a `admin`,
  `bibliotecario` e `leitor`;
- `auditoria` com índice por `id DESC`;
- `outbox_evento` com índice parcial para eventos pendentes;
- `inbox_evento` (`evento_id UNIQUE`) e `notificacoes` (`evento_id UNIQUE`).

Datas usam `TIMESTAMPTZ` e são mapeadas para `chrono::DateTime<Utc>`. A busca
de livros usa `ILIKE` com escape de `%`, `_` e `\`.

## Consistência do empréstimo

- Criar empréstimo e devolver são transações que gravam empréstimo + auditoria
  + evento de outbox.
- A criação usa `INSERT ... SELECT ... WHERE NOT EXISTS` para empréstimo ativo;
  o índice único parcial é a garantia final. Duas requisições concorrentes
  resultam em um `201` e um `409` (testado em `tests/api.rs`).
- O payload do outbox é preenchido na mesma transação; o evento nunca existe
  sem o empréstimo e vice-versa.

## Mensageria

```mermaid
sequenceDiagram
    participant API as POST /emprestimos
    participant PG as PostgreSQL
    participant R as Relay
    participant MQ as RabbitMQ
    participant W as Worker
    API->>PG: BEGIN; INSERT emprestimo/auditoria/outbox; COMMIT
    R->>PG: SELECT ... WHERE publicado_em IS NULL FOR UPDATE SKIP LOCKED
    R->>MQ: basic_publish (persistente) + publisher confirm
    R->>PG: UPDATE outbox SET publicado_em = now()
    MQ-->>W: delivery (fila biblioteca.eventos)
    W->>PG: BEGIN; INSERT inbox ON CONFLICT DO NOTHING
    alt evento novo
        W->>PG: INSERT notificacoes; COMMIT
        W->>MQ: basic_ack
    else evento repetido
        W->>PG: COMMIT sem notificação
        W->>MQ: basic_ack
    end
    Note over MQ,W: payload inválido ou 3 falhas transitórias → nack(requeue=false) → DLQ
```

Topologia declarada de forma idempotente:

- exchange durável `biblioteca.eventos` (direct);
- fila durável `biblioteca.eventos` com `x-dead-letter-exchange =
  biblioteca.dlx` e `x-dead-letter-routing-key = evento.falha`, ligada às
  routing keys `emprestimo.criado` e `emprestimo.devolvido`;
- exchange durável `biblioteca.dlx` e fila durável `biblioteca.eventos.dlq`
  ligada a `evento.falha`.

O worker de relay e o consumidor reconectam com backoff se o broker cair, e
encerram pelo mesmo `CancellationToken` no shutdown do processo.

## Segurança

- Senhas nunca são gravadas em texto puro nem logadas; hash Argon2id gerado e
  verificado em `spawn_blocking`.
- Token JWT HS256 validado com algoritmo fixo, `iss`, `aud` e claims
  obrigatórias; segredo mínimo de 32 bytes em `SecretBox`.
- Primeiro admin via `ADMIN_USER`/`ADMIN_PASSWORD` somente quando a tabela de
  usuários está vazia.
- Role de runtime sem DDL; migrations separadas por `MIGRATE_DATABASE_URL`.
- Erros internos não vazam detalhe para o cliente (500 genérico + log).
