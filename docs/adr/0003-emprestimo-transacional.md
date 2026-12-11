# ADR 0003 — Empréstimo transacional com checagem atômica

- **Status**: aceito
- **Data**: 2026-12-11

## Contexto

A regra "um empréstimo ativo por livro" precisa valer mesmo com duas
requisições simultâneas. No SQLite em WAL, uma transação que lê e depois
escreve pode falhar com `SQLITE_BUSY_SNAPSHOT` quando outra conexão escreve no
meio, mesmo com `busy_timeout`. Além disso, uma checagem "SELECT disponível →
INSERT" em conexões diferentes cria janela de corrida.

## Decisão

1. **Checagem e escrita na mesma instrução**:

   ```sql
   INSERT INTO emprestimos (livro_id, leitor, emprestado_em, devolucao_prevista)
   SELECT ?, ?, ?, ?
   WHERE NOT EXISTS (
       SELECT 1 FROM emprestimos WHERE livro_id = ? AND devolvido_em IS NULL
   );
   ```

   O `SELECT` é avaliado já sob o lock de escrita, então duas requisições não
   podem passar juntas. `rows_affected == 0` significa livro indisponível.

2. **Índice único parcial como garantia final**:

   ```sql
   CREATE UNIQUE INDEX idx_emprestimo_ativo
       ON emprestimos (livro_id)
       WHERE devolvido_em IS NULL;
   ```

   Qualquer violação de unicidade é convertida em 409 (`livro-indisponivel`).

3. **Transações curtas**: as pré-checagens (livro existe, empréstimo existe)
   usam conexões avulsas; a transação contém apenas a escrita e o commit.
   Isso elimina o cenário de upgrade de snapshot que gera `database is locked`.

4. **Devolução idempotente na escrita**:

   ```sql
   UPDATE emprestimos SET devolvido_em = ? WHERE id = ? AND devolvido_em IS NULL;
   ```

   `rows_affected == 0` → 409 (`emprestimo-ja-devolvido`).

## Consequências

**Positivas**

- Regra garantida no banco e no serviço, sem lock explícito.
- Teste de concorrência determinístico: um 201 e um 409.
- Nenhuma transação longa segurando o banco.

**Negativas**

- A regra aparece em dois lugares (SQL e serviço), o que exige manter os dois
  coerentes.
- `BEGIN IMMEDIATE` seria outra opção, mas o sqlx não expõe essa variante de
  forma direta no `Pool::begin`, e a instrução atômica resolve o problema sem
  SQL manual de transação.

## Alternativas descartadas

- **`SELECT` + `INSERT` em transação deferred**: sofre upgrade de snapshot.
- **Lock em memória (`Mutex`/`singleflight`)**: só funciona com uma instância e
  não protege o banco.
- **`SELECT FOR UPDATE`**: o SQLite não suporta.
