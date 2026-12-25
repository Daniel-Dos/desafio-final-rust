# ADR 0001 — PostgreSQL com role de runtime separada

- **Status**: aceito
- **Data**: 2026-12-18

## Contexto

A trilha intermediária exige banco relacional de produção, concorrência real e
postura de menor privilégio. SQLite da versão básica não cobre tipos nativos
(`TIMESTAMPTZ`, `JSONB`), `FOR UPDATE SKIP LOCKED` nem isolamento mais fino.

## Decisão

Usar **PostgreSQL 17** com `sqlx 0.9` (`runtime-tokio`, `postgres`, `migrate`,
`macros`, `chrono`, `json`) e queries em runtime:

- migrations embutidas em `migrations/0001..0007`;
- `DATABASE_URL` aponta para a role `biblioteca_app`, sem DDL;
- `MIGRATE_DATABASE_URL` (opcional) aponta para a role administradora e é usado
  apenas no startup; o pool de migrations é fechado em seguida;
- `docker/postgres-init.sql` cria a role e aplica `ALTER DEFAULT PRIVILEGES`
  para que tabelas e sequences criadas pelas migrations aceitem DML;
- empréstimo ativo garantido por `INSERT ... SELECT ... WHERE NOT EXISTS` e
  índice único parcial.

## Consequências

**Positivas**

- Banco e API com privilégios separados; DDL não fica disponível ao runtime.
- `JSONB` para payload do outbox e `TIMESTAMPTZ` sem conversão de texto.
- Teste de integração exercita de fato a role de menor privilégio.

**Negativas**

- Requer PostgreSQL no desenvolvimento/CI.
- Queries em runtime não são validadas em tempo de compilação (cobertas por
  testes de integração).

## Alternativas descartadas

- **SQLite**: não atende aos objetivos de concorrência/tipos da trilha.
- **`sqlx::query!` com cache offline**: exige banco no build e arquivo `.sqlx`
  versionado; runtime simplifica o build didático.
