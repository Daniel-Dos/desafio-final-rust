# Desafio final — Let's Rust

Este repositório reúne duas soluções de referência para o projeto final do
curso **Let's Rust**, no mesmo domínio de biblioteca (autores, livros,
empréstimos e devoluções):

| Pasta | Trilha | Stack principal | Documentação |
| --- | --- | --- | --- |
| [`basico/`](basico/) | Básica | Rust, `axum`, `sqlx` + SQLite, Docker | [basico/README.md](basico/README.md) |
| [`intermediario/`](intermediario/) | Intermediária | Rust, `axum`, `sqlx` + PostgreSQL, RabbitMQ, JWT/Argon2id, OpenTelemetry/Prometheus | [intermediario/README.md](intermediario/README.md) |

As duas pastas são workspaces Cargo independentes: cada uma tem o próprio
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` e `compose.yaml`. Escolha
uma delas para compilar e rodar:

```bash
cd basico && cargo test --workspace
# ou
cd intermediario && cargo test --workspace
```

## O que muda entre as versões

- **`basico/`**: foco no modelo de ownership, camadas
  `routes → service → repo`, erros Problem Details, empréstimo transacional e
  SQLite. Bom ponto de partida para quem está concluindo a trilha básica.
- **`intermediario/`**: parte da mesma base de domínio e acrescenta os oito
  módulos da trilha intermediária — threads/async, macros de validação,
  PostgreSQL com `sqlx`, arquitetura/serde, RabbitMQ com outbox/inbox/DLQ,
  segurança com JWT HS256 e Argon2id, performance com `rayon`/`criterion`/LTO
  e observabilidade com Docker e CI.

Cada pasta tem seus próprios testes, documentação de arquitetura, ADRs e
rubrica. O [projeto final da trilha intermediária](https://daniel-dos.github.io/Rust-curso-pt-br/rust-middle/projeto-final)
descreve o enunciado completo e os critérios de avaliação.

## Publicação do site do curso

A página do projeto final vive no repositório do curso
(`Rust-curso-pt-br`) e aponta para as duas pastas deste repositório.
