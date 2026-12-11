# ADR 0001 — Workspace com domínio puro e API em camadas

- **Status**: aceito
- **Data**: 2026-12-11

## Contexto

O desafio final precisa demonstrar separação real de responsabilidades, não só
um CRUD que funciona. O risco mais comum é a regra de negócio se misturar com
SQL e com tipos HTTP, o que torna o código difícil de testar e de evoluir.

## Decisão

Organizar o projeto como workspace Cargo com duas crates:

- `biblioteca-core`: tipos de domínio (`Autor`, `Livro`, `Emprestimo`),
  validações e erros. Sem `axum`, `sqlx`, `tokio` ou `serde`.
- `biblioteca-api`: binário + biblioteca com `dto`, `routes`, `service`, `repo`
  e módulos de suporte (`config`, `db`, `error`, `state`, `telemetry`, `app`).

A crate `biblioteca-api` também é uma biblioteca (`src/lib.rs`) para que os
testes de integração possam montar o `Router` real. O `main.rs` fica só com a
composição (config → telemetria → pool → serviço → estado → router → serve).

Regras de dependência:

```text
routes -> dto -> core
routes -> service -> repo -> sqlx
error  -> core
```

## Consequências

**Positivas**

- Regras testáveis sem banco nem HTTP (testes rápidos e determinísticos).
- Impossível usar `serde` ou SQL no domínio por construção (deps separadas).
- Troca de banco ou de framework HTTP afeta apenas `api`.

**Negativas**

- Mais arquivos e conversões (DTO ⇄ domínio ⇄ linha do banco).
- Duplicação pequena e intencional entre tipos de entrada/saída.

## Alternativas descartadas

- **Crate única com módulos**: mais simples, mas não impede o vazamento de
  dependências para o domínio.
- **Clean Architecture com traits para repositório**: adiciona indireção sem
  ganho neste escopo; o SQL continua isolado no `repo`.
