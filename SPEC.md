# Especificação do desafio final: Biblioteca API

Este documento é o contrato de implementação da solução de referência do
desafio final do curso Let's Rust. A solução deve ser um workspace Rust
modular, testável e pronto para rodar com Docker.

## Objetivo

Construir uma API HTTP para gerenciar autores, livros e empréstimos de uma
biblioteca. O foco é demonstrar boas práticas de Rust e separação de
responsabilidades, não apenas um CRUD.

## Domínio

### Autor

- `Autor { id: AutorId, nome: String }`
- `NovoAutor { nome: String }`
- Regras: nome obrigatório, com espaços removidos nas pontas, no máximo 120
  caracteres.
- Não é permitido remover autor que possui livros (409).

### Livro

- `Livro { id: LivroId, titulo, isbn, ano, autor_id, disponivel }`
- `NovoLivro { titulo, isbn, ano, autor_id }`
- `AtualizarLivro { titulo, isbn, ano, autor_id }`
- Regras:
  - título obrigatório, com espaços removidos, no máximo 200 caracteres;
  - ISBN com 10 ou 13 dígitos após remover hífens e espaços;
  - ano entre 1500 e o ano atual;
  - autor precisa existir (422 com `autorId` no array `errors`);
  - ISBN único;
  - `disponivel` é calculado pela ausência de empréstimo ativo.
- Não é permitido remover livro que possui qualquer empréstimo (409), para
  preservar o histórico.

### Empréstimo

- `Emprestimo { id, livro_id, livro_titulo, leitor, emprestado_em,
  devolucao_prevista, devolvido_em }`
- `StatusEmprestimo { Ativo, Devolvido }`, derivado de `devolvido_em`.
- `NovoEmprestimo { livro_id, leitor, devolucao_prevista }`
- Regras:
  - leitor obrigatório, com espaços removidos, no máximo 120 caracteres;
  - `devolucao_prevista` no futuro e no máximo 60 dias à frente;
  - livro precisa existir;
  - livro não pode ter outro empréstimo ativo;
  - devolução só é permitida para empréstimo ativo;
  - devolver duas vezes devolve 409.

## API HTTP

Base: `http://127.0.0.1:8080`

### Autores

| Método | Rota | Resposta |
| --- | --- | --- |
| `POST` | `/autores` | 201 + `Location` + `AutorResponse` |
| `GET` | `/autores?limite=&offset=` | 200 + lista |
| `GET` | `/autores/{id}` | 200 ou 404 |
| `DELETE` | `/autores/{id}` | 204, 404 ou 409 |

### Livros

| Método | Rota | Resposta |
| --- | --- | --- |
| `POST` | `/livros` | 201 + `Location` + `LivroResponse` |
| `GET` | `/livros?autorId=&disponivel=&q=&limite=&offset=` | 200 + lista |
| `GET` | `/livros/{id}` | 200 ou 404 |
| `PUT` | `/livros/{id}` | 200, 404, 409 ou 422 |
| `DELETE` | `/livros/{id}` | 204, 404 ou 409 |

### Empréstimos

| Método | Rota | Resposta |
| --- | --- | --- |
| `POST` | `/emprestimos` | 201 + `Location` + `EmprestimoResponse` |
| `GET` | `/emprestimos?status=ativo|devolvido&livroId=&limite=&offset=` | 200 + lista |
| `GET` | `/emprestimos/{id}` | 200 ou 404 |
| `POST` | `/emprestimos/{id}/devolucao` | 200, 404 ou 409 |

### Saúde e métricas

| Método | Rota | Resposta |
| --- | --- | --- |
| `GET` | `/health/live` | 200 |
| `GET` | `/health/ready` | 200 ou 503 |
| `GET` | `/metrics` | texto Prometheus |

## Contratos JSON

### AutorRequest

```json
{ "nome": "Machado de Assis" }
```

### AutorResponse

```json
{ "id": 1, "nome": "Machado de Assis" }
```

### LivroRequest

```json
{ "titulo": "Dom Casmurro", "isbn": "9788535910663", "ano": 1899, "autorId": 1 }
```

### LivroResponse

```json
{
  "id": 1,
  "titulo": "Dom Casmurro",
  "isbn": "9788535910663",
  "ano": 1899,
  "autorId": 1,
  "disponivel": true
}
```

### EmprestimoRequest

```json
{ "livroId": 1, "leitor": "Ana", "devolucaoPrevista": "2026-12-20T00:00:00Z" }
```

### EmprestimoResponse

```json
{
  "id": 1,
  "livroId": 1,
  "livroTitulo": "Dom Casmurro",
  "leitor": "Ana",
  "emprestadoEm": "2026-12-11T12:00:00Z",
  "devolucaoPrevista": "2026-12-20T00:00:00Z",
  "devolvidoEm": null,
  "status": "ativo"
}
```

## Status HTTP e erros

- 201 com `Location` na criação.
- 200 em leitura e atualização.
- 204 em remoção.
- 400 para JSON malformado, path inválido ou query inválida.
- 404 para recurso inexistente.
- 409 para conflito: ISBN duplicado, livro indisponível, autor com livros,
  livro com empréstimos, empréstimo já devolvido.
- 415 para `Content-Type` diferente de `application/json`.
- 422 para validação de regra de negócio, incluindo `autorId` inexistente em
  livro;
- 500 para falha inesperada, sem vazar detalhes internos.

Erros devem usar `application/problem+json` (RFC 9457) com `type`, `title`,
`status`, `detail` e, quando houver, `errors`.

## Banco de dados

- SQLite por padrão.
- Migrations em `crates/biblioteca-api/migrations/`.
- `PRAGMA foreign_keys = ON`, WAL e `busy_timeout`.
- `isbn` com `UNIQUE`.
- Empréstimo ativo único por livro:

```sql
CREATE UNIQUE INDEX idx_emprestimo_ativo
    ON emprestimos (livro_id)
    WHERE devolvido_em IS NULL;
```

- Datas gravadas como texto RFC 3339.
- Foreign keys com `ON DELETE RESTRICT`.
- Empréstimo e devolução executados em transação.

## Arquitetura

```text
biblioteca-core (lib)
  autor, livro, emprestimo, erro, validacao

biblioteca-api (bin)
  main        composição: config, telemetry, pool, repo, service, state, serve
  app         Router, layers e fallback
  config      leitura de ambiente
  db          pool e migrations
  error       ApiError, IntoResponse e Problem Details
  state       AppState com service, pool e métricas
  telemetry   tracing, request id, métricas e graceful shutdown
  dto         request, response e query params
  routes      handlers HTTP por recurso
  service     regras de negócio e transações
  repo        SQL e mapeamento de linhas
```

O core não depende de `axum`, `sqlx`, `tokio` nem `serde`. A API converte DTOs
HTTP para tipos do core e vice-versa. O `main.rs` só faz composição.

## Estrutura de arquivos

```text
desafio-final-rust/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── rust-toolchain.toml
├── Dockerfile
├── compose.yaml
├── .dockerignore
├── .gitignore
├── .github/workflows/ci.yml
├── crates/
│   ├── biblioteca-core/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── autor.rs
│   │       ├── livro.rs
│   │       ├── emprestimo.rs
│   │       ├── erro.rs
│   │       └── validacao.rs
│   └── biblioteca-api/
│       ├── Cargo.toml
│       ├── migrations/
│       │   ├── 0001_autores.sql
│       │   ├── 0002_livros.sql
│       │   └── 0003_emprestimos.sql
│       ├── src/
│       │   ├── main.rs
│       │   ├── app.rs
│       │   ├── config.rs
│       │   ├── db.rs
│       │   ├── error.rs
│       │   ├── state.rs
│       │   ├── telemetry.rs
│       │   ├── dto/
│       │   │   ├── mod.rs
│       │   │   ├── paginacao.rs
│       │   │   ├── autor.rs
│       │   │   ├── livro.rs
│       │   │   └── emprestimo.rs
│       │   ├── routes/
│       │   │   ├── mod.rs
│       │   │   ├── autores.rs
│       │   │   ├── livros.rs
│       │   │   ├── emprestimos.rs
│       │   │   └── health.rs
│       │   ├── service/
│       │   │   ├── mod.rs
│       │   │   ├── autor.rs
│       │   │   ├── livro.rs
│       │   │   └── emprestimo.rs
│       │   └── repo/
│       │       ├── mod.rs
│       │       ├── autor.rs
│       │       ├── livro.rs
│       │       └── emprestimo.rs
│       └── tests/
│           ├── common/mod.rs
│           ├── autores.rs
│           ├── livros.rs
│           └── emprestimos.rs
└── docs/
    ├── requisitos.md
    ├── arquitetura.md
    ├── rubrica.md
    └── adr/
        ├── 0001-workspace-e-camadas.md
        ├── 0002-sqlite-e-sqlx.md
        ├── 0003-emprestimo-transacional.md
        └── 0004-erros-e-problem-details.md
```

## Dependências

Workspace com `resolver = "3"`, `edition = "2024"`, `rust-version = "1.100"`.
Usar as versões do curso:

- `anyhow = "1.0.105"`
- `axum = "0.8.9"`
- `chrono = { version = "0.4", features = ["serde"] }`
- `metrics = "0.25.1"`
- `metrics-exporter-prometheus = "0.19.0"`
- `serde = { version = "1.0.230", features = ["derive"] }`
- `serde_json = "1"`
- `sqlx = { version = "0.9.1", default-features = false, features = ["runtime-tokio", "sqlite", "migrate", "macros", "chrono"] }`
- `thiserror = "2.0.21"`
- `tokio = { version = "1.54.1", features = ["full"] }`
- `tower = { version = "0.5", features = ["util"] }`
- `tower-http = { version = "0.7.1", features = ["trace", "request-id"] }`
- `tracing = "0.1.44"`
- `tracing-subscriber = { version = "0.3.23", features = ["env-filter", "json"] }`
- `tempfile = "3"` (dev-dependency)

## Boas práticas obrigatórias

- `#![forbid(unsafe_code)]` e `#![warn(missing_docs)]` nos crates.
- Sem `unwrap` ou `expect` em handlers, serviços e repositórios.
- `anyhow` só no `main` e no startup.
- `thiserror` no core para erros de domínio e validação.
- `ApiError` no `api` centraliza status HTTP e Problem Details.
- SQL só no `repo`; regra de negócio só no `service`; HTTP só no `routes`.
- `main.rs` fino.
- `AppState` clonável, com `Arc<Service>`, pool e métricas.
- Testes unitários no core e testes de integração da API.
- `cargo fmt --all -- --check` e `cargo clippy --all-targets -- -D warnings`.
- CI verde em `fmt`, `clippy` e `test`.
- Docker multi-stage, non-root e healthcheck.

## Testes de integração

Usar `tower::ServiceExt::oneshot` com o `Router` da aplicação. O helper de teste
deve:

- criar `SqlitePool` com `sqlite::memory:` e `max_connections(1)`, ou arquivo
  temporário quando o teste precisar de concorrência;
- rodar as migrations;
- montar repo, service, state e router.

Casos mínimos:

- autor: criar, listar, buscar, remover, validar nome, 404, 409 ao remover com
  livros;
- livro: criar, listar com filtros, buscar, atualizar, remover, ISBN duplicado
  409, validação 422, 409 ao remover com empréstimo;
- empréstimo: criar, listar por status, buscar, devolver, segundo empréstimo
  409, segunda devolução 409, data no passado 422, livro inexistente 404;
- concorrência: dois empréstimos simultâneos para o mesmo livro, um 201 e um
  409.

## README e documentação

O `README.md` deve conter:

- descrição e aviso de solução de referência;
- link para o curso;
- diagrama Mermaid de system design;
- arquitetura e mapa de pastas;
- requisitos resumidos;
- como rodar localmente e com Docker;
- exemplos de `curl`;
- testes, CI e decisões;
- desafios extras.

`docs/arquitetura.md` deve explicar camadas, fluxo, transações, erros e testes.
`docs/rubrica.md` deve trazer a autoavaliação. Os ADRs devem registrar as
decisões principais.

## Branch starter

Criar a branch `starter` com a mesma estrutura, mas com as implementações
principais em `todo!()` e instruções no README. A branch `main` fica com a
solução completa.

## Critérios de aceite

- `cargo fmt --all -- --check` passa.
- `cargo clippy --all-targets -- -D warnings` passa.
- `cargo test --workspace` passa.
- Docker build e `docker compose up` funcionam.
- CI do GitHub Actions fica verde.
- Nenhum handler tem SQL ou regra de negócio.
- O core não depende de `axum`, `sqlx`, `tokio` nem `serde`.
- O README explica como rodar e lista os endpoints.
