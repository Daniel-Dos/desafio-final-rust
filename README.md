# desafio-final-rust
Solução de referência do desafio final do curso Let's Rust

## Sobre

Este repositório contém a solução de referência do desafio final do curso
Let's Rust — uma API HTTP para gerenciar autores, livros e empréstimos de uma
biblioteca, construída com Rust workspace modular.

O foco é demonstrar boas práticas de Rust: separação de camadas, tipos
tipados, testes automatizados, observabilidade e deploy com Docker.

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

# Atualizar livro
curl -X PUT http://127.0.0.1:8080/livros/1 \
  -H "Content-Type: application/json" \
  -d '{"titulo": "Dom Casmurro Atualizado"}'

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

### Health Checks e Métricas

```bash
# Health check simples
curl http://127.0.0.1:8080/health/live

# Health check de readiness
curl http://127.0.0.1:8080/health/ready

# Métricas Prometheus
curl http://127.0.0.1:8080/metrics
```

### Exemplos de Erros

```bash
# Erro 404 - recurso inexistente
curl http://127.0.0.1:8080/autores/999

# Erro 409 - conflito (ex: empréstimo ativo)
curl -X POST http://127.0.0.1:8080/emprestimos \
  -H "Content-Type: application/json" \
  -d '{"livroId": 1, "leitor": "Ana", "devolucaoPrevista": "2026-12-20T00:00:00Z"}'

# Segundo empréstimo para mesmo livro retorna 409
curl -X POST http://127.0.0.1:8080/emprestimos \
  -H "Content-Type: application/json" \
  -d '{"livroId": 1, "leitor": "Maria", "devolucaoPrevista": "2026-12-25T00:00:00Z"}'

# Segundsa devolução de empréstimo já devolvido retorna 409
curl -X POST http://127.0.0.1:8080/emprestimos/1/devolucao
```