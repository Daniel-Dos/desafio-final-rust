# ADR 0002 — SQLite com sqlx e migrations embutidas

- **Status**: aceito
- **Data**: 2026-12-11

## Contexto

A solução de referência precisa rodar localmente com um comando e em um
container sem serviço externo, mantendo testes de integração rápidos e
isolados.

## Decisão

Usar **SQLite** com **sqlx 0.9** (`runtime-tokio`, `sqlite`, `migrate`,
`macros`, `chrono`):

- URL padrão `sqlite://data/biblioteca.db`, diretório criado automaticamente;
- conexão configurada com `foreign_keys = ON`, `journal_mode = WAL`,
  `synchronous = NORMAL` e `busy_timeout = 5s`;
- migrations em `crates/biblioteca-api/migrations/` aplicadas no startup via
  `sqlx::migrate!` (embutidas no binário);
- `isbn TEXT NOT NULL UNIQUE`;
- FKs com `ON DELETE RESTRICT` para preservar o histórico;
- datas gravadas como texto RFC 3339 (`YYYY-MM-DDTHH:MM:SSZ`), convertidas no
  `repo` com `chrono`;
- queries em runtime (`sqlx::query_as`/`QueryBuilder`) em vez de `query!`.

## Justificativas

- **WAL** permite leituras concorrentes com uma escrita curta.
- **`busy_timeout`** evita `database is locked` em picos pequenos.
- **FK + RESTRICT** garantem integridade mesmo se a regra for esquecida no
  serviço; a violação é mapeada para 409.
- **Migrations embutidas** simplificam o deploy em container e os testes.
- **Queries em runtime** evitam exigir `DATABASE_URL` no `cargo build` e um
  banco preparado no CI; os testes de integração cobrem o SQL.

## Consequências

**Positivas**

- Zero infraestrutura externa; testes usam arquivo temporário.
- Build reproduzível sem banco disponível.

**Negativas**

- Sem checagem de SQL em tempo de compilação (mitigada pelos testes).
- Escrita serializada; para carga alta, migrar para PostgreSQL (o SQL está
  concentrado em `repo/`).
- Datas como texto exigem parsing cuidadoso no mapeamento.

## Alternativas descartadas

- **PostgreSQL**: mais próximo de produção, porém adiciona serviço externo e
  complexidade de CI/Docker para um desafio didático.
- **ORM (SeaORM/Diesel)**: esconde o SQL e reduz o valor didático.
- **`sqlx::query!`**: melhor checagem, pior ergonomia de build/teste.
