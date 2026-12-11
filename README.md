# desafio-final-rust
Solução de referência do desafio final do curso Let's Rust

## Sobre

Este repositório contém a solução de referência do desafio final do curso
Let's Rust — uma API HTTP para gerenciar autores, livros e empréstimos de uma
biblioteca, construída com Rust workspace modular.

O foco é demonstrar boas práticas de Rust: separação de camadas, tipos
tipados, testes automatizados, observabilidade e deploy com Docker.

## Estrutura

O workspace possui duas crates:

- `biblioteca-core` (lib) — domínio puro: tipos `Autor`, `Livro`, `Emprestimo`,
  validações e erros. **Não depende de `axum`, `sqlx`, `tokio` nem `serde`.**
- `biblioteca-api` (bin) — API HTTP com `axum 0.8`, `sqlx 0.9`, `tokio 1.54.1`,
  SQLite, migrations, Problem Details (RFC 9457), health checks, métricas Prometheus,
  Docker multi-stage e CI/GitHub Actions.

## Executando

### Desenvolvimento rápido (SQLite em memória)

```bash
cargo check --workspace
cargo test --workspace  # 75 testes em 9 suites
```

### Com Docker (milestones completos)

```bash
docker compose up -d
```

### Executar a API manualmente

```bash
cargo run -p biblioteca-api
# API disponível em http://127.0.0.1:8080
```

## Branches

- `main` — solução completa
- `starter` — mesma estrutura, implementações em `todo!()` para o aluno começar

## Testes

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

## Referência

- [SPEC.md](./SPEC.md) — contrato completo com domínio, endpoints,
  contratos JSON, status HTTP, banco de dados e Arquitetura (ADRs)
- [docs/](./docs/) — documentação técnica (arquitetura, requisitos, rubrica, ADRs)