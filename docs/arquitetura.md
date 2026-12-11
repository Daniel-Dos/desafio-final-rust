# Arquitetura — Biblioteca API

## 1. Visão geral

```mermaid
flowchart TB
    Cliente["Cliente HTTP"] -->|JSON| Router

    subgraph API["biblioteca-api"]
        direction TB
        Router["Router + layers<br/>trace · request-id · métricas · segurança"]
        Routes["routes/<br/>autores · livros · emprestimos · health"]
        DTO["dto/<br/>JSON ⇄ domínio"]
        Service["service/<br/>regras · transações"]
        Repo["repo/<br/>SQL"]
        Router --> Routes --> DTO --> Service --> Repo
    end

    Core["biblioteca-core<br/>autor · livro · emprestimo · validacao · erro"]
    DTO --> Core
    Service --> Core
    Repo --> SQLite[("SQLite WAL")]
    Router --> Prom["Prometheus"]
```

## 2. Camadas

| Camada | Arquivo(s) | Regra |
| --- | --- | --- |
| Domínio | `crates/biblioteca-core/src/*` | tipos e regras; sem I/O |
| Contratos | `dto/` | `serde`, `camelCase`, conversão e validação de query |
| HTTP | `routes/` | extração, chamada ao serviço, resposta |
| Negócio | `service/` | pré-condições, transações, conflitos |
| Dados | `repo/` | SQL, mapeamento de linhas, datas |
| Composição | `main.rs` | config, telemetria, pool, router, serve |
| Suporte | `app.rs`, `config.rs`, `db.rs`, `error.rs`, `state.rs`, `telemetry.rs` | infraestrutura |

Regra de ouro: **se a linha tem SQL, ela pertence ao `repo`; se tem
`StatusCode`, pertence a `routes`/`error`; se expressa uma regra do domínio,
pertence ao `core` ou ao `service`.**

## 3. Fluxo de uma requisição

```mermaid
sequenceDiagram
    participant C as Cliente
    participant L as Layers
    participant R as routes
    participant S as service
    participant P as repo
    participant DB as SQLite

    C->>L: POST /emprestimos
    L->>L: request id, trace, métricas
    L->>R: request
    R->>R: ApiJson + dto::para_dominio (validação)
    R->>S: criar_emprestimo(NovoEmprestimo)
    S->>P: livro::existe (conexão avulsa)
    P->>DB: SELECT EXISTS
    S->>P: emprestimo::criar (transação)
    P->>DB: INSERT ... SELECT ... WHERE NOT EXISTS
    S->>P: emprestimo::buscar
    R-->>C: 201 + Location + JSON
```

1. Os layers adicionam request id, tracing, métricas e cabeçalhos de segurança.
2. O handler extrai `State`, `ApiPath`/`ApiQuery` e `ApiJson`.
3. O DTO valida e converte em tipo do core (`NovoLivro`, `NovoEmprestimo`…).
4. O serviço faz as pré-checagens e executa a escrita em transação.
5. O DTO de resposta converte o domínio em JSON `camelCase`.
6. Qualquer erro atravessa `ApiError`, que o transforma em Problem Details.

## 4. Transações e concorrência

O SQLite roda em WAL com `busy_timeout` de 5 s. Para não cair em conflito de
snapshot, as **leituras de pré-checagem usam uma conexão avulsa** e a
**transação contém apenas a escrita**:

```mermaid
sequenceDiagram
    participant A as Requisição A
    participant B as Requisição B
    participant DB as SQLite (WAL)

    A->>DB: BEGIN
    B->>DB: BEGIN
    A->>DB: INSERT ... SELECT WHERE NOT EXISTS
    Note over DB: A obtém o lock de escrita
    B->>DB: INSERT ... SELECT WHERE NOT EXISTS
    Note over DB: B aguarda o lock (busy_timeout)
    A->>DB: COMMIT
    B->>DB: reavalia NOT EXISTS → 0 linhas
    B->>DB: ROLLBACK
    Note over A,B: resultado: um 201 e um 409
```

- A checagem de disponibilidade fica **dentro da instrução SQL**, avaliada já
  sob o lock de escrita — dois empréstimos simultâneos não podem ambos passar.
- O índice único parcial `idx_emprestimo_ativo` é a garantia final; se o
  SQLite ainda devolver violação de unicidade, o serviço converte em 409.
- Devolução usa `UPDATE ... WHERE devolvido_em IS NULL`; `rows_affected == 0`
  vira 409, mesmo em corrida.
- Criação/atualização de livro e remoções também usam transação curta para a
  escrita, com checagens fora dela.
- `ON DELETE RESTRICT` protege o histórico: FK violada vira 409 no serviço.

Detalhes em [`adr/0003-emprestimo-transacional.md`](./adr/0003-emprestimo-transacional.md).

## 5. Erros

`ApiError` é o único ponto que decide status HTTP e corpo:

| Situação | Status | `type` |
| --- | --- | --- |
| validação do domínio | 422 | `dados-invalidos` |
| recurso inexistente | 404 | `recurso-nao-encontrado` |
| rota desconhecida | 404 | `rota-nao-encontrada` |
| ISBN duplicado | 409 | `isbn-duplicado` |
| autor com livros | 409 | `autor-com-livros` |
| livro com empréstimos | 409 | `livro-com-emprestimos` |
| livro indisponível | 409 | `livro-indisponivel` |
| empréstimo já devolvido | 409 | `emprestimo-ja-devolvido` |
| JSON/path/query inválidos | 400 | `json-invalido` / `requisicao-invalida` |
| `Content-Type` errado | 415 | `midia-nao-suportada` |
| falha inesperada | 500 | `erro-interno` (detalhe só no log) |

O extrator `ApiJson` converte rejeições do axum: `MissingJsonContentType` vira
415 e qualquer outra (corpo malformado, tipos errados) vira 400, como pede o
SPEC. `ApiQuery`/`ApiPath` devolvem 400 no mesmo formato.

## 6. Observabilidade

- **Logs**: `tracing` com `EnvFilter` (`RUST_LOG`); JSON em produção
  (`APP_ENV=production`), texto em desenvolvimento.
- **Request id**: `tower-http::request_id` com gerador próprio (contador
  hexadecimental), propagado em `x-request-id`.
- **Métricas** (`/metrics`): `http_requests_total` com `method`, `path` e
  `status`; histograma `http_request_duration_seconds`.
- **Saúde**: `/health/live` (processo) e `/health/ready` (`SELECT 1`).
- **Shutdown**: `SIGINT`/`SIGTERM` drenam requisições antes de encerrar.

## 7. Banco

- migrations embutidas no binário (`sqlx::migrate!`);
- `isbn TEXT NOT NULL UNIQUE`;
- `emprestimos.livro_id` com FK `ON DELETE RESTRICT`;
- índice único parcial `idx_emprestimo_ativo (livro_id) WHERE devolvido_em IS NULL`;
- datas em texto RFC 3339 com segundos e `Z`;
- `PRAGMA foreign_keys = ON`, WAL, `busy_timeout = 5s` por conexão.

## 8. Testes

| Tipo | Onde | Cobertura |
| --- | --- | --- |
| Unitário | `biblioteca-core` | regras de autor, livro, empréstimo, erro |
| Integração | `tests/*.rs` | fluxo HTTP completo com SQLite real |
| Concorrência | `tests/emprestimos.rs` | dois empréstimos simultâneos → 201 + 409 |

O helper `tests/common/mod.rs` cria um arquivo temporário (`tempfile`), aplica
as migrations, monta `Servico`/`AppState`/`Router` e envia requisições com
`tower::ServiceExt::oneshot` — sem abrir portas.

## 9. Trade-offs

- **Queries em runtime**: sem `sqlx::query!` para não exigir `DATABASE_URL` em
  tempo de compilação; a validação vem dos testes de integração.
- **SQLite**: simples de operar e testar; o desenho de camadas permite trocar
  por PostgreSQL mexendo apenas em `repo`/`db`.
- **Listagens como array**: contrato mínimo; não há envelope de paginação com
  total para evitar COUNT extra.
- **Autor inexistente ao criar livro**: devolve 404 (recurso referenciado não
  existe) em vez de 422.
