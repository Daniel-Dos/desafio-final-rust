# desafio-final-rust

Solução de referência do desafio final do curso Let's Rust: uma API HTTP para
gerenciar autores, livros e empréstimos de uma biblioteca, em workspace Rust com
`axum`, `sqlx` e SQLite.

## Sobre

O projeto demonstra boas práticas de Rust em um serviço real:

- workspace com `biblioteca-core` (domínio puro) e `biblioteca-api` (HTTP e
  banco);
- camadas `routes → service → repo` com dependências em uma única direção;
- erros tipados e respostas no formato Problem Details (RFC 9457);
- um empréstimo ativo por livro garantido por transação e índice único parcial;
- logs estruturados, `x-request-id`, métricas Prometheus e health checks;
- imagem Docker multi-stage, non-root e com `HEALTHCHECK`.

Decisões registradas em [docs/adr](docs/adr) e arquitetura em
[docs/arquitetura.md](docs/arquitetura.md).

## Requisitos

- Rust 1.100 (fixado em `rust-toolchain.toml`);
- Docker e Docker Compose, se quiser rodar em container.

## Variáveis de ambiente

| Variável | Padrão | Descrição |
| --- | --- | --- |
| `APP_ADDR` | `0.0.0.0:8080` | Endereço TCP em que a API escuta |
| `DATABASE_URL` | `sqlite://data/biblioteca.db` | URL do SQLite; o diretório é criado automaticamente |
| `RUST_LOG` | `info` | Filtro do `tracing` (ex.: `debug`, `tower_http=debug`) |
| `APP_ENV` | `development` | `production` emite logs JSON |
| `APP_MAX_CONEXOES` | `5` | Tamanho máximo do pool de conexões |

Os valores de desenvolvimento estão em [.env.example](.env.example).

## Executando

### Local, sem Docker

```bash
cargo run -p biblioteca-api
# API em http://127.0.0.1:8080
```

As migrations são aplicadas no startup e o banco é criado do zero em
`data/biblioteca.db`.

### Com Docker

```bash
docker compose up --build -d
docker compose ps          # o serviço fica "healthy"
```

A imagem final roda como usuário `app` (UID 10001) e o volume `data` guarda o
banco SQLite.

### Testes e qualidade

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace      # 77 testes em 9 suites
```

## Endpoints

| Método | Rota | Sucesso | Descrição |
| --- | --- | --- | --- |
| `GET` | `/autores?limite=&offset=` | 200 | Lista autores |
| `POST` | `/autores` | 201 + `Location` | Cria autor |
| `GET` | `/autores/{id}` | 200 | Busca autor |
| `DELETE` | `/autores/{id}` | 204 | Remove autor sem livros |
| `GET` | `/livros?autorId=&disponivel=&q=&limite=&offset=` | 200 | Lista e filtra livros |
| `POST` | `/livros` | 201 + `Location` | Cria livro |
| `GET` | `/livros/{id}` | 200 | Busca livro |
| `PUT` | `/livros/{id}` | 200 | Substitui livro |
| `DELETE` | `/livros/{id}` | 204 | Remove livro sem empréstimos |
| `GET` | `/emprestimos?status=ativo\|devolvido&livroId=&limite=&offset=` | 200 | Lista empréstimos |
| `POST` | `/emprestimos` | 201 + `Location` | Registra empréstimo |
| `GET` | `/emprestimos/{id}` | 200 | Busca empréstimo |
| `POST` | `/emprestimos/{id}/devolucao` | 200 | Registra devolução |
| `GET` | `/health/live` | 200 | Liveness (não consulta o banco) |
| `GET` | `/health/ready` | 200 / 503 | Readiness (consulta o banco) |
| `GET` | `/metrics` | 200 | Métricas Prometheus |

Erros usam `application/problem+json` com `type`, `title`, `status`, `detail` e,
em validação, `errors`. Status: 400, 404, 409, 415, 422, 500 e 503.

## Requisições HTTP (cURL)

### Autores

```bash
# Criar um novo autor
curl -X POST http://127.0.0.1:8080/autores \
  -H "Content-Type: application/json" \
  -d '{"nome": "Machado de Assis"}'

# Listar autores com paginação
curl "http://127.0.0.1:8080/autores?limite=20&offset=0"

# Buscar autor por ID
curl http://127.0.0.1:8080/autores/1

# Remover autor (409 se possuir livros)
curl -X DELETE http://127.0.0.1:8080/autores/1
```

### Livros

```bash
# Criar um novo livro
curl -X POST http://127.0.0.1:8080/livros \
  -H "Content-Type: application/json" \
  -d '{"titulo": "Dom Casmurro", "isbn": "9788535910663", "ano": 1899, "autorId": 1}'

# Listar livros com filtros
curl "http://127.0.0.1:8080/livros?autorId=1&disponivel=true&limite=20&offset=0"

# Buscar livro por ID
curl http://127.0.0.1:8080/livros/1

# Atualizar livro (PUT substitui o recurso: envie todos os campos)
curl -X PUT http://127.0.0.1:8080/livros/1 \
  -H "Content-Type: application/json" \
  -d '{"titulo": "Dom Casmurro", "isbn": "9788535910663", "ano": 1899, "autorId": 1}'

# Remover livro (409 se tiver empréstimo)
curl -X DELETE http://127.0.0.1:8080/livros/1
```

### Empréstimos

```bash
# Criar um novo empréstimo
curl -X POST http://127.0.0.1:8080/emprestimos \
  -H "Content-Type: application/json" \
  -d '{"livroId": 1, "leitor": "Ana", "devolucaoPrevista": "2026-12-20T00:00:00Z"}'

# Listar empréstimos por status
curl "http://127.0.0.1:8080/emprestimos?status=ativo&livroId=1"

# Buscar empréstimo por ID
curl http://127.0.0.1:8080/emprestimos/1

# Processar devolução
curl -X POST http://127.0.0.1:8080/emprestimos/1/devolucao
```

### Health checks e métricas

```bash
curl http://127.0.0.1:8080/health/live
curl http://127.0.0.1:8080/health/ready
curl http://127.0.0.1:8080/metrics
```

### Exemplos de erros

```bash
# 404 - recurso inexistente
curl http://127.0.0.1:8080/autores/999

# 409 - segundo empréstimo ativo para o mesmo livro
curl -X POST http://127.0.0.1:8080/emprestimos \
  -H "Content-Type: application/json" \
  -d '{"livroId": 1, "leitor": "Maria", "devolucaoPrevista": "2026-12-25T00:00:00Z"}'

# 409 - segunda devolução do mesmo empréstimo
curl -X POST http://127.0.0.1:8080/emprestimos/1/devolucao

# 422 - autor inexistente no corpo
curl -X POST http://127.0.0.1:8080/livros \
  -H "Content-Type: application/json" \
  -d '{"titulo": "Livro", "isbn": "1234567890", "ano": 2000, "autorId": 99}'
```

## Limitações conhecidas

- SQLite tem um escritor por vez; o pool é pequeno e as transações são curtas,
  mas cenários de carga alta pedem Postgres (extra opcional do desafio).
- Não há autenticação, rate limit nem CORS configurado.
- A paginação é por `limite`/`offset`, não por cursor; listas muito grandes
  sofrem com o custo do `OFFSET`.
- Datas são gravadas como texto RFC 3339 no SQLite.
- O `type` do Problem Details usa o domínio fictício
  `https://lets-rust.dev/problemas/...`.

## Estrutura

```text
crates/
├── biblioteca-core/   # domínio puro: autor, livro, empréstimo, validação
└── biblioteca-api/    # HTTP, banco, observabilidade
    ├── migrations/    # 0001_autores, 0002_livros, 0003_emprestimos
    ├── src/           # app, routes, service, repo, dto, error, telemetry
    └── tests/         # integração por recurso + common/mod.rs
docs/                  # arquitetura, requisitos, rubrica e ADRs
```
