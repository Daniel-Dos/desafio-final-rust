# ADR 0003 — JWT HS256 e Argon2id com autorização por papel

- **Status**: aceito
- **Data**: 2026-12-18

## Contexto

O domínio administrativo precisa de autenticação stateless, hash forte de
senhas e autorização baseada em papéis (`admin`, `bibliotecario`, `leitor`).

## Decisão

- Senhas armazenadas como hash **Argon2id** (`argon2 0.6`), geradas/verificadas
  em `spawn_blocking`. Usuário inexistente verifica contra hash falso para
  equalizar o tempo de resposta.
- Tokens **JWT HS256** (`jsonwebtoken 12` com feature `rust_crypto`) com
  `sub`, `papel`, `iss`, `aud` e `exp`; validação fixa algoritmo, emissor,
  audiência e claims obrigatórias.
- Segredo, senha do admin e URLs sensíveis em `SecretBox`; `Debug` não expõe
  valores.
- Extractor `Autenticado` lê `Authorization: Bearer` e os handlers chamam
  `exigir_admin`/`exigir_catalogo`.
- Primeiro admin criado no startup somente quando não há usuários, usando
  `ADMIN_USER`/`ADMIN_PASSWORD`.

## Consequências

**Positivas**

- API stateless e simples de escalar; autorização explícita nas rotas.
- Sem vazamento de segredo em `Debug`/logs; 401/403 padronizados em Problem
  Details.

**Negativas**

- Revogação de token exige troca de segredo ou expiração curta (padrão 1 h).
- HS256 pressupõe segredo compartilhado; para múltiplos emissores, migrar para
  RS256/EdDSA.

## Alternativas descartadas

- **Sessões em banco**: adiciona estado e tabela de sessões sem necessidade.
- **Senha com SHA-256/salt simples**: inadequado para senhas.
