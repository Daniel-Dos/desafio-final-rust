# Rubrica de autoavaliação — Solução intermediária

Cada item indica peso sugerido e evidência no repositório.

## Domínio e regras (20 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| D1 | Regras de autor, livro, empréstimo e devolução preservadas | 6 | `biblioteca-core`, testes unitários | ✅ |
| D2 | Validação com macros no core | 4 | `biblioteca-core/src/validacao.rs` | ✅ |
| D3 | Empréstimo concorrente atômico (um 201, um 409) | 5 | `repo/emprestimo.rs`, teste de integração | ✅ |
| D4 | Papéis e usuários no domínio | 5 | `biblioteca-core/src/usuario.rs`, `service/usuario.rs` | ✅ |

## Persistência e mensageria (25 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| P1 | PostgreSQL + `sqlx 0.9` com migrations versionadas | 5 | `db.rs`, `migrations/` | ✅ |
| P2 | Role de runtime sem DDL | 4 | `compose.yaml`, `docker/postgres-init.sql`, teste com `biblioteca_app` | ✅ |
| P3 | Outbox na mesma transação do empréstimo | 5 | `service/emprestimo.rs` | ✅ |
| P4 | Relay com publisher confirm e backoff | 4 | `messaging::relay_um_ciclo`, teste real | ✅ |
| P5 | Inbox idempotente (sem notificação duplicada) | 4 | `messaging::processar_evento`, teste real | ✅ |
| P6 | DLQ via DLX para falha permanente | 3 | `messaging`, teste real de DLQ | ✅ |

## Segurança e arquitetura (25 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| S1 | JWT HS256 com `iss`, `aud`, `exp` e algoritmo fixo | 5 | `auth.rs` + testes unitários | ✅ |
| S2 | Argon2id e hash falso para usuário inexistente | 4 | `auth.rs`, `service/usuario.rs` | ✅ |
| S3 | Autorização por papel (401/403) | 4 | extractor `Autenticado`, rotas, testes | ✅ |
| S4 | Bootstrap de admin só quando vazio | 2 | `service::garantir_admin` | ✅ |
| S5 | Trilha de auditoria nas escritas | 3 | `repo/auditoria.rs`, `service/*` | ✅ |
| S6 | Camadas sem vazamento (SQL só em `repo`) | 4 | inspeção de `routes`/`service`/`repo` | ✅ |
| S7 | Segredos em `SecretBox`, sem log de senha | 3 | `config.rs` | ✅ |

## Performance, qualidade e operação (30 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| Q1 | Importação CSV com `rayon` e relatório de erros | 5 | `import.rs`, `tests/api.rs` | ✅ |
| Q2 | Benchmark `criterion` | 3 | `benches/importacao.rs` | ✅ |
| Q3 | Perfil release com LTO | 2 | `Cargo.toml` | ✅ |
| Q4 | `cargo fmt --check`, `clippy -D warnings`, testes | 4 | CI e execução local | ✅ |
| Q5 | `cargo deny check` configurado | 2 | `deny.toml` | ✅ |
| Q6 | Observabilidade (logs, request id, métricas, health) | 5 | `telemetry.rs`, `routes/health.rs` | ✅ |
| Q7 | Shutdown gracioso de HTTP e workers | 3 | `main.rs`, `CancellationToken` | ✅ |
| Q8 | Docker multi-stage, non-root, healthcheck e Compose | 3 | `Dockerfile`, `compose.yaml` | ✅ |
| Q9 | CI separado por versão com serviços reais | 3 | `.github/workflows/ci.yml` | ✅ |

## Documentação (bônus)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| B1 | README com variáveis, rotas e exemplos | 2 | `README.md` | ✅ |
| B2 | Arquitetura, requisitos, performance e ADRs | 3 | `docs/` | ✅ |
