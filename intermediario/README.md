# Biblioteca API — solução intermediária

Solução de referência do projeto final da trilha intermediária do curso
**Let's Rust**: a mesma biblioteca (autores, livros, empréstimos e devoluções)
da versão básica, agora executada em **PostgreSQL**, com **RabbitMQ**,
autenticação **JWT + Argon2id**, auditoria, importação CSV paralela e
observabilidade.

O código Rust usa a referência do curso: **Rust 1.100** e **edition 2024**;
o workspace tem `forbid(unsafe_code)` e `missing_docs` como `warn`.

## Requisitos

- Rust 1.100 (fixado em `rust-toolchain.toml`);
- Docker e Docker Compose para PostgreSQL, RabbitMQ e o container da API.

## Como rodar

### Com Docker Compose (tudo junto)

```bash
docker compose up --build -d
docker compose ps
curl http://127.0.0.1:8080/health/live
```

O `compose.yaml` sobe:

- `postgres:17-alpine` com a role administradora `biblioteca` (migrations/DDL);
- `rabbitmq:4-management-alpine` com a management UI em `http://127.0.0.1:15672`;
- a API na porta `8080`, usando a role `biblioteca_app` em tempo de execução.
  O script [`docker/postgres-init.sql`](docker/postgres-init.sql) cria essa role
  sem privilégio de DDL e concede apenas DML nas tabelas/sequences.

As migrations são aplicadas no startup via `MIGRATE_DATABASE_URL` (role
administradora); o pool usado pelos handlers fica limitado a
`DATABASE_URL` (role de menor privilégio).

### Local, só a infraestrutura em Docker

```bash
docker compose up -d postgres rabbitmq
cp .env.example .env
set -a && . ./.env && set +a
cargo run -p biblioteca-api
```

O primeiro administrador é criado no startup quando a tabela `usuarios` está
vazia, usando `ADMIN_USER` e `ADMIN_PASSWORD`. Depois disso, crie os demais
usuários via `POST /usuarios` com o token de admin.

## Variáveis de ambiente

| Variável | Padrão | Descrição |
| --- | --- | --- |
| `APP_ADDR` | `0.0.0.0:8080` | Endereço TCP da API |
| `APP_ENV` | `development` | `production` emite logs JSON |
| `APP_MAX_CONEXOES` | `10` | Tamanho máximo do pool |
| `DATABASE_URL` | `postgres://biblioteca_app:biblioteca_app@localhost:5432/biblioteca` | Pool da API (role de runtime) |
| `MIGRATE_DATABASE_URL` | — | Opcional; role administradora para migrations. Se ausente, migra com `DATABASE_URL` |
| `RABBITMQ_URL` | `amqp://guest:guest@localhost:5672/%2f` | Broker AMQP |
| `OUTBOX_INTERVALO_MS` | `500` | Intervalo mínimo (50 ms) entre ciclos do relay |
| `JWT_SECRET` | — (obrigatório) | Segredo HMAC-SHA256 com pelo menos 32 bytes |
| `JWT_ISS` / `JWT_AUD` | `biblioteca-api` / `biblioteca-web` | `iss` e `aud` validados nos tokens |
| `JWT_EXPIRATION_SECONDS` | `3600` | Validade do token (1 a 86400 s) |
| `CORS_ALLOWED_ORIGINS` | vazio | Lista separada por vírgula; vazio = mesma origem |
| `ADMIN_USER` / `ADMIN_PASSWORD` | — | Bootstrap do primeiro admin quando não há usuários |
| `RUST_LOG` | `info` | Filtro do `tracing` |

Os valores de desenvolvimento estão em [.env.example](.env.example).

## Autenticação e autorização

- `POST /auth/login` recebe `{ "usuario", "senha" }`, verifica a senha com
  **Argon2id** (com hash falso para equalizar o tempo de usuário inexistente) e
  devolve `{ access_token, token_type, expires_in }`.
- Tokens são **JWT HS256** com `sub`, `papel`, `iss`, `aud` e `exp`; o
  `Validation` fixa algoritmo HS256, emissor, audiência e claims obrigatórias.
- Papéis: `admin`, `bibliotecario` e `leitor`.
  - rotas públicas: `POST /auth/login`, `GET /health/live`, `GET /health/ready`;
  - leitura do catálogo/empréstimos: qualquer usuário autenticado;
  - escrita no catálogo, importação e empréstimos/devoluções: `admin` ou
    `bibliotecario`;
  - `GET/POST /usuarios`, `GET /auditoria` e `GET /metrics`: apenas `admin`.

Erros de autenticação/autorização também seguem Problem Details (RFC 9457):
401 para token ausente/inválido, 403 para papel insuficiente.

## Endpoints

| Método | Rota | Papel mínimo | Sucesso | Descrição |
| --- | --- | --- | --- | --- |
| `POST` | `/auth/login` | público | 200 | Emite access token JWT |
| `GET` | `/health/live` | público | 200 | Liveness |
| `GET` | `/health/ready` | público | 200/503 | Verifica Postgres e RabbitMQ |
| `GET` | `/metrics` | admin | 200 | Métricas Prometheus |
| `GET` | `/usuarios` | admin | 200 | Lista usuários (sem hash) |
| `POST` | `/usuarios` | admin | 201 + `Location` | Cria usuário |
| `GET` | `/usuarios/{id}` | admin | 200 | Busca usuário (sem hash) |
| `GET` | `/auditoria?limite=&offset=` | admin | 200 | Trilha de auditoria |
| `GET` | `/autores?limite=&offset=` | autenticado | 200 | Lista autores |
| `POST` | `/autores` | bibliotecário | 201 + `Location` | Cria autor |
| `GET` | `/autores/{id}` | autenticado | 200 | Busca autor |
| `DELETE` | `/autores/{id}` | bibliotecário | 204 | Remove autor sem livros |
| `GET` | `/livros?autorId=&disponivel=&q=&limite=&offset=` | autenticado | 200 | Lista/filtra livros |
| `POST` | `/livros` | bibliotecário | 201 + `Location` | Cria livro |
| `POST` | `/livros/importar` | bibliotecário | 200 | Importa CSV (`Content-Type: text/csv`) |
| `GET` | `/livros/{id}` | autenticado | 200 | Busca livro |
| `PUT` | `/livros/{id}` | bibliotecário | 200 | Substitui livro |
| `DELETE` | `/livros/{id}` | bibliotecário | 204 | Remove livro sem empréstimos |
| `GET` | `/emprestimos?status=&livroId=&limite=&offset=` | autenticado | 200 | Lista empréstimos |
| `POST` | `/emprestimos` | bibliotecário | 201 + `Location` | Empresta livro |
| `GET` | `/emprestimos/{id}` | autenticado | 200 | Busca empréstimo |
| `POST` | `/emprestimos/{id}/devolucao` | bibliotecário | 200 | Devolve livro |

Exemplos rápidos:

```bash
TOKEN=$(curl -s -X POST http://127.0.0.1:8080/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"usuario":"admin","senha":"troque-esta-senha-forte"}' | jq -r .access_token)

curl -s http://127.0.0.1:8080/livros -H "Authorization: Bearer $TOKEN"

curl -s -X POST http://127.0.0.1:8080/livros/importar \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: text/csv' \
  --data-binary $'titulo,isbn,ano,autorId\nDom Casmurro,978-85-359-1066-3,1899,1\n'
```

O CSV espera o cabeçalho exato `titulo,isbn,ano,autorId`. Linhas inválidas são
listadas em `erros` (com número da linha, cabeçalho = linha 1) sem abortar o
lote; ISBNs repetidos no arquivo ou já existentes no banco viram erro da linha.
Cabeçalho errado devolve 400.

## Mensageria: outbox, inbox e DLQ

Criar ou devolver um empréstimo grava na **mesma transação** o empréstimo, a
auditoria e um evento em `outbox_evento` (`emprestimo.criado` ou
`emprestimo.devolvido`). O relay (worker em background) lê lotes pendentes com
`FOR UPDATE SKIP LOCKED`, publica no exchange `biblioteca.eventos` com
**publisher confirm** e mensagem persistente (`delivery_mode=2`), e marca
`publicado_em`. Falhas de publicação incrementam `tentativas` e aplicam
backoff exponencial.

O consumidor lê a fila `biblioteca.eventos` com `basic_qos(10)` e ack manual:

- registra `event_id` em `inbox_evento` (`UNIQUE`) e cria a notificação na
  mesma transação; reentrega do mesmo evento é reconhecida como duplicada sem
  criar outra notificação;
- payload inválido ou tipo desconhecido recebe `nack(requeue=false)` e vai para
  a **DLQ** `biblioteca.eventos.dlq` via `x-dead-letter-exchange`
  (`biblioteca.dlx`) e `x-dead-letter-routing-key` (`evento.falha`);
- falha transitória de banco é repetida até 3 tentativas com backoff e jitter;
  esgotadas as tentativas, vai para a DLQ.

Os workers compartilham um `CancellationToken` e são encerrados no shutdown
gracioso (SIGINT/SIGTERM), assim como o servidor HTTP e o pool.

## Observabilidade

- Logs estruturados via `tracing` (`tracing-subscriber`), JSON em produção.
- `x-request-id` gerado/propagado e usado como `correlation_id` dos eventos do
  outbox.
- Métricas Prometheus em `/metrics`: latência e contagem HTTP, empréstimos
  criados/devolvidos, eventos publicados/falhos, notificações criadas e
  duplicatas detectadas pelo inbox.
- `GET /health/live` não depende de serviços; `GET /health/ready` checa
  Postgres e RabbitMQ com timeout curto.
- Cabeçalhos de segurança básicos (`nosniff`, `X-Frame-Options: DENY`,
  `Referrer-Policy`, CSP restritiva).

## Testes, qualidade e performance

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace              # unitários + doctest; integração pulada sem env
cargo build --release               # perfil com LTO thin e 1 codegen unit
cargo bench --no-run                # benchmark Criterion da importação
cargo deny check                    # política de licenças/avisos em deny.toml
```

O teste de integração ponta a ponta (`crates/biblioteca-api/tests/api.rs`)
usa Postgres e RabbitMQ reais. Rode com a infraestrutura do `compose.yaml`:

```bash
docker compose up -d postgres rabbitmq
TEST_DATABASE_URL='postgres://biblioteca_app:biblioteca_app@localhost:5432/biblioteca' \
TEST_MIGRATE_DATABASE_URL='postgres://biblioteca:biblioteca@localhost:5432/biblioteca' \
TEST_RABBITMQ_URL='amqp://guest:guest@localhost:5672/%2f' \
cargo test -p biblioteca-api --test api -- --nocapture
```

Ele cobre 401/403/409/415/422, CRUD, importação, empréstimo concorrente,
outbox transacional, publisher confirm, consumidor idempotente, DLQ, auditoria
e `/metrics`. Sem `TEST_DATABASE_URL`, o teste é ignorado (e os demais testes
passam normalmente).

Para medir a importação:

```bash
cargo bench -p biblioteca-api --bench importacao
```

O benchmark analisa um CSV sintético de 20 000 linhas; os números absolutos
dependem da máquina. Metodologia e leitura em
[docs/performance.md](docs/performance.md).

## Documentação

- [Arquitetura](docs/arquitetura.md)
- [Requisitos](docs/requisitos.md)
- [Performance e benchmark](docs/performance.md)
- [Rubrica de autoavaliação](docs/rubrica.md)
- ADRs em [docs/adr](docs/adr)

### SQS/Floci como extra opcional

A implementação principal usa RabbitMQ. O mesmo padrão de outbox/inbox pode
ser trocado por SQS local com Floci (emulador AWS) como exercício extra, sem
alterar o domínio: basta um adaptador que publique o payload do outbox com
`MessageDeduplicationId = event_id` e um consumidor idempotente apoiado na
mesma inbox. Esse caminho não é necessário para o certificado.
