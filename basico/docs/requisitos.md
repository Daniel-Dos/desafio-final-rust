# Requisitos — Biblioteca API

Este documento detalha o contrato de [`SPEC.md`](../SPEC.md) em requisitos
verificáveis. A solução de referência implementa todos os itens marcados como
obrigatórios.

## 1. Objetivo

Oferecer uma API HTTP para gerenciar autores, livros e empréstimos de uma
biblioteca, demonstrando boas práticas de Rust: workspace, separação de
camadas, erros tipados, testes automatizados, observabilidade e deploy com
Docker.

## 2. Personas

| Persona | Necessidade |
| --- | --- |
| Bibliotecário | cadastrar acervo, emprestar e receber devoluções |
| Leitor | consultar disponibilidade |
| Operação | monitorar saúde, métricas e logs |

## 3. Requisitos funcionais

### RF-01 Autor

- criar autor com nome aparado, obrigatório, máximo 120 caracteres;
- listar autores com `limite` e `offset`;
- consultar autor por identificador;
- remover autor apenas quando não possuir livros.

### RF-02 Livro

- criar livro com título obrigatório (máx. 200), ISBN com 10 ou 13 dígitos
  (hífens e espaços removidos) e ano entre 1500 e o ano corrente;
- garantir ISBN único;
- exigir autor existente (422 com `autorId` em `errors`);
- calcular `disponivel` pela ausência de empréstimo ativo;
- listar livros filtrando por `autorId`, `disponivel` e `q` (título ou ISBN);
- consultar livro por identificador;
- atualizar livro (substituição completa);
- remover livro apenas quando não possuir empréstimos.

### RF-03 Empréstimo

- criar empréstimo com leitor obrigatório (máx. 120) e `devolucaoPrevista`
  no futuro e a no máximo 60 dias;
- exigir livro existente e sem empréstimo ativo;
- registrar `emprestadoEm` no momento da criação;
- listar empréstimos filtrando por `status` (`ativo`/`devolvido`) e `livroId`;
- consultar empréstimo por identificador;
- devolver empréstimo ativo, gravando `devolvidoEm`;
- recusar segunda devolução.

### RF-04 Operação

- `GET /health/live` sempre responde 200 se o processo está vivo;
- `GET /health/ready` responde 200 apenas quando o banco responde;
- `GET /metrics` expõe métricas no formato Prometheus;
- encerrar graciosamente com `SIGINT`/`SIGTERM`.

## 4. Requisitos não funcionais

| Código | Requisito |
| --- | --- |
| RNF-01 | `cargo fmt --all -- --check` sem diferenças |
| RNF-02 | `cargo clippy --all-targets -- -D warnings` sem avisos |
| RNF-03 | `cargo test --workspace` verde |
| RNF-04 | Core sem dependência de `axum`, `sqlx`, `tokio` ou `serde` |
| RNF-05 | SQL somente em `repo`; regra de negócio somente em `service`; HTTP somente em `routes` |
| RNF-06 | Sem `unwrap`/`expect` em handlers, serviços e repositórios |
| RNF-07 | `anyhow` apenas no `main`/startup |
| RNF-08 | Erros da API em `application/problem+json` (RFC 9457) |
| RNF-09 | 500 sem vazar detalhes internos |
| RNF-10 | SQLite com `foreign_keys = ON`, WAL e `busy_timeout` |
| RNF-11 | Empréstimo e devolução executados em transação |
| RNF-12 | Índice único parcial garante um empréstimo ativo por livro |
| RNF-13 | Docker multi-stage, non-root e com healthcheck |
| RNF-14 | Pipeline de CI com fmt, clippy e testes |
| RNF-15 | Logs estruturados, request id e métricas de requisição |
| RNF-16 | Shutdown gracioso e timeouts de aquisição de conexão |

## 5. Contratos

Os contratos JSON estão em [`SPEC.md`](../SPEC.md#contratos-json). Pontos de
atenção implementados:

- identificadores numéricos (`i64`);
- campos em `camelCase` (`autorId`, `devolucaoPrevista`, `livroTitulo`,
  `emprestadoEm`, `devolvidoEm`);
- datas em RFC 3339 UTC (`2026-12-11T12:00:00Z`);
- `disponivel` calculado, não armazenado;
- `status` derivado de `devolvidoEm`;
- listagens devolvem um array JSON puro;
- criação devolve `Location` com o caminho do recurso.

## 6. Critérios de aceite

- [x] `cargo fmt --all -- --check` passa.
- [x] `cargo clippy --all-targets -- -D warnings` passa.
- [x] `cargo test --workspace` passa.
- [x] Docker build e `docker compose up` funcionam.
- [x] CI do GitHub Actions fica verde.
- [x] Nenhum handler tem SQL ou regra de negócio.
- [x] O core não depende de `axum`, `sqlx`, `tokio` nem `serde`.
- [x] O README explica como rodar e lista os endpoints.
- [x] Dois empréstimos simultâneos para o mesmo livro resultam em 201 e 409.
