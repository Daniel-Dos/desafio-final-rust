# Rubrica de autoavaliação — Biblioteca API

Use esta rubrica para avaliar a solução (ou a sua própria implementação na
branch `starter`). Cada item tem o critério, o peso sugerido e a evidência de
onde ele é atendido nesta solução de referência.

## Domínio e regras (30 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| D1 | Autor com nome aparado, obrigatório e limite de 120 | 3 | `core/src/autor.rs` + testes | ✅ |
| D2 | Autor com livros não pode ser removido (409) | 4 | `service/autor.rs`, teste `remove_autor_com_livros_devolve_409` | ✅ |
| D3 | Título obrigatório até 200 e ano entre 1500 e o atual | 4 | `core/src/livro.rs` | ✅ |
| D4 | ISBN normalizado com 10/13 dígitos e único | 5 | `core/src/livro.rs`, `repo/livro.rs`, teste de 409 | ✅ |
| D5 | Autor precisa existir ao criar/atualizar livro (422 com `autorId` em `errors`) | 3 | `service/livro.rs`, testes dedicados | ✅ |
| D6 | `disponivel` derivado de empréstimo ativo | 4 | `repo/livro.rs` (`NOT EXISTS`) | ✅ |
| D7 | Livro com empréstimo não pode ser removido (409) | 4 | `service/livro.rs`, teste dedicado | ✅ |
| D8 | Prazo no futuro e até 60 dias | 3 | `core/src/emprestimo.rs` | ✅ |
| D9 | Um empréstimo ativo por livro | 5 | `INSERT ... SELECT` + índice único + teste de concorrência | ✅ |
| D10 | Segunda devolução devolve 409 | 3 | `service/emprestimo.rs` | ✅ |

## API HTTP (20 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| A1 | Rotas e verbos conforme o SPEC | 5 | `routes/*.rs` | ✅ |
| A2 | 201 com `Location`, 204 sem corpo | 4 | `routes/mod.rs::criado` | ✅ |
| A3 | JSON `camelCase` e datas RFC 3339 | 4 | `dto/*.rs` | ✅ |
| A4 | 400/404/409/415/422/500 nos casos previstos | 4 | `error.rs` + testes | ✅ |
| A5 | Problem Details (RFC 9457) com `errors` | 3 | `error.rs` | ✅ |

## Arquitetura e qualidade (25 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| Q1 | Core sem `axum`/`sqlx`/`tokio`/`serde` | 5 | `core/Cargo.toml` | ✅ |
| Q2 | SQL só no `repo`, regra só no `service` | 5 | inspeção de `routes/`/`service/` | ✅ |
| Q3 | `main.rs` fino, composição apenas | 3 | `main.rs` | ✅ |
| Q4 | `AppState` clonável com serviço, pool e métricas | 3 | `state.rs` | ✅ |
| Q5 | Sem `unwrap`/`expect` no código de produção | 3 | handlers/service/repo | ✅ |
| Q6 | `anyhow` só no startup | 2 | `main.rs`, `config.rs`, `db.rs` | ✅ |
| Q7 | `#![forbid(unsafe_code)]` e `#![warn(missing_docs)]` | 2 | `lib.rs` dos dois crates | ✅ |
| Q8 | Erros tipados com `thiserror` | 2 | `core/src/erro.rs`, `service/mod.rs` | ✅ |

## Banco de dados (10 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| B1 | Migrations versionadas | 2 | `migrations/` | ✅ |
| B2 | `foreign_keys`, WAL e `busy_timeout` | 3 | `db.rs` | ✅ |
| B3 | Índice único parcial de empréstimo ativo | 3 | `0003_emprestimos.sql` | ✅ |
| B4 | Transações em empréstimo e devolução | 2 | `service/emprestimo.rs` | ✅ |

## Testes (10 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| T1 | Unitários do core | 2 | 24 testes | ✅ |
| T2 | Integração com `oneshot` | 3 | `tests/*.rs` | ✅ |
| T3 | Casos de 404/409/422 | 3 | `tests/autores.rs`, `tests/livros.rs`, `tests/emprestimos.rs` | ✅ |
| T4 | Concorrência (201 + 409) | 2 | `emprestimos_simultaneos_resultam_em_um_201_e_um_409` | ✅ |

## Operação e entrega (5 pontos)

| # | Critério | Peso | Evidência | Status |
| --- | --- | --- | --- | --- |
| O1 | Docker multi-stage, non-root, healthcheck | 1 | `Dockerfile` | ✅ |
| O2 | `compose.yaml` com volume SQLite | 1 | `compose.yaml` | ✅ |
| O3 | CI com fmt, clippy e test | 1 | `.github/workflows/ci.yml` | ✅ |
| O4 | README com diagrama, execução, curl | 1 | `README.md` | ✅ |
| O5 | Documentação e ADRs | 1 | `docs/` | ✅ |

## Como usar a rubrica

1. Rode `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`
   e `cargo test --workspace`.
2. Marque cada item com a evidência encontrada (arquivo + teste).
3. Itens parciais valem metade do peso; itens ausentes valem zero.
4. Abaixo de 70 pontos, revise as camadas antes de avançar: normalmente o
   problema está em SQL vazando para o handler ou regra duplicada.
