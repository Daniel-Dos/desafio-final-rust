# ADR 0004 — Erros centralizados em Problem Details (RFC 9457)

- **Status**: aceito
- **Data**: 2026-12-11

## Contexto

A API tem muitos erros previsíveis (validação, recurso inexistente, conflito)
e um imprevisível (falha interna). Sem um ponto único de conversão, cada
handler inventaria um formato e um status, e detalhes internos vazariam para o
cliente.

## Decisão

- O domínio usa `ErroDominio` (`thiserror`) com `Validacao`, `NaoEncontrado` e
  `Conflito` (com `Conflito::codigo()` estável).
- O serviço embrulha domínio e falhas de repositório em `ErroServico`.
- A camada HTTP define `ApiError`, que implementa `IntoResponse` e produz
  **sempre** `application/problem+json`:

  ```json
  {
    "type": "https://lets-rust.dev/problemas/isbn-duplicado",
    "title": "Conflito de estado",
    "status": 409,
    "detail": "já existe um livro com este ISBN"
  }
  ```

- Validação inclui `errors: [{ "campo": "nome", "mensagem": "é obrigatório" }]`.
- Falhas internas viram 500 com `detail` genérico; o erro real só vai para o
  log (`tracing::error!`).
- Extratores próprios (`ApiJson`, `ApiQuery`, `ApiPath`) padronizam rejeições:
  `Content-Type` errado → 415; JSON/path/query inválidos → 400.

## Consequências

**Positivas**

- Contrato de erro uniforme e documentável.
- Handlers não escolhem status: só propagam `?`.
- Nenhum detalhe interno (SQL, path) chega ao cliente.

**Negativas**

- `ApiError` precisa de mapeamento explícito para cada novo conflito.
- `From<ErroServico>` trata falhas de repositório como 500; conflitos de banco
  precisam ser mapeados no serviço (única, FK) para virar 409.

## Alternativas descartadas

- **`StatusCode` direto nos handlers**: formato inconsistente e vazamento de
  detalhes.
- **`anyhow` na API inteira**: perde a distinção entre 4xx e 5xx.
- **`application/json` para erros**: fora do padrão adotado pelo desafio.
