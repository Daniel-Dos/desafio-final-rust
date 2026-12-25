# Requisitos — Biblioteca API intermediária

## Domínio

Mantém as regras da versão básica:

- autor com nome obrigatório (até 120 caracteres) e remoção bloqueada quando
  possui livros;
- livro com título até 200, ano entre 1500 e o atual, ISBN normalizado para 10
  ou 13 dígitos e único, autor existente (422 com erro no campo `autorId`);
- empréstimo com prazo no futuro e até 60 dias, um empréstimo ativo por livro;
- devolução única (segunda devolução devolve 409);
- livro com empréstimos no histórico não pode ser removido.

## Requisitos da trilha intermediária

| # | Requisito | Onde é atendido |
| --- | --- | --- |
| R1 | Programação assíncrona e concorrência com `tokio` | `main.rs`, workers de mensageria, `spawn_blocking` para CPU-bound |
| R2 | Macros de validação no domínio | `biblioteca-core/src/validacao.rs` (`validar_campos!`, `validar_ou_erro!`) |
| R3 | PostgreSQL com `sqlx 0.9` e migrations versionadas | `db.rs`, `repo/*.rs`, `migrations/0001..0007` |
| R4 | Arquitetura em camadas e serde nos DTOs | `routes`/`service`/`repo`/`dto`, `camelCase` |
| R5 | Outbox transacional e publicação com confirm | `service/emprestimo.rs`, `messaging::relay_um_ciclo` |
| R6 | Consumidor idempotente com inbox | `messaging::processar_evento`, `inbox_evento` |
| R7 | Retry com backoff e DLQ | `messaging` (`MAX_TENTATIVAS`, DLX/DLQ) |
| R8 | Autenticação JWT HS256 e autorização por papel | `auth.rs`, extractor `Autenticado`, rotas |
| R9 | Senhas com Argon2id | `auth::gerar_hash`/`verificar_senha`, `service/usuario.rs` |
| R10 | Trilha de auditoria | `auditoria`, gravada nas escritas, consultada por admin |
| R11 | Hardening de dependências | `deny.toml`, `cargo deny check` |
| R12 | Importação CSV paralela com `rayon` | `import.rs`, `POST /livros/importar` |
| R13 | Benchmark com `criterion` e release com LTO | `benches/importacao.rs`, perfil `release` |
| R14 | Observabilidade e shutdown gracioso | `telemetry.rs`, `/metrics`, `/health/*`, `CancellationToken` |
| R15 | Docker multi-stage, non-root e Compose com Postgres/RabbitMQ | `Dockerfile`, `compose.yaml`, `docker/postgres-init.sql` |
| R16 | CI com fmt, clippy, testes, build e deny | `.github/workflows/ci.yml` na raiz |
| R17 | Testes de integração reais | `crates/biblioteca-api/tests/api.rs` |

## Contrato HTTP

- Erros seguem Problem Details (`application/problem+json`) com `type`,
  `title`, `status`, `detail` e `errors` (campo/mensagem) quando aplicável.
- `201` inclui `Location`; `204` não tem corpo; JSON em `camelCase`; datas em
  RFC 3339.
- Códigos: 200, 201, 204, 400 (JSON/query/path/CSV estruturalmente inválidos),
  401, 403, 404, 409, 415, 422 e 500 sem vazamento de detalhes.

## Não objetivos

- SQS/Floci é extra opcional; a referência principal é RabbitMQ.
- Escrita de usuários/auditoria via outros protocolos (gRPC etc.) não faz
  parte do escopo.
