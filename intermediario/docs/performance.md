# Performance e benchmark da importação

## Estratégia

- **Parse em paralelo com `rayon`**: `analisar_lote` lê o CSV com `csv` e
  valida/normaliza cada linha via `into_par_iter`, mantendo a ordem original
  dos erros ao final.
- **Inserção em lote**: os livros aceitos são inseridos em blocos de 500 com
  `QueryBuilder` (`INSERT ... ON CONFLICT (isbn) DO NOTHING RETURNING isbn`),
  em uma única transação com o restante da operação.
- **Release enxuto**: perfil `release` com `lto = "thin"`, `codegen-units = 1`
  e `strip = "symbols"`; o perfil `bench` herda release com `debug = true`
  para profiling.
- **CPU-bound fora do runtime async**: hash Argon2id roda em
  `spawn_blocking`; a validação/parse do CSV usa o pool global do `rayon`.

## Benchmark

`crates/biblioteca-api/benches/importacao.rs` mede `analisar_lote` sobre um
CSV sintético de 20 000 linhas geradas em memória (parse + validação do
domínio, sem banco). Execução:

```bash
cargo bench -p biblioteca-api --bench importacao
```

O Criterion infere o intervalo de medição e reporta tempo médio/estimativas com
intervalo de confiança. **Não use números fixos de outro computador**: compare
execuções na mesma máquina, idealmente com a máquina ociosa, e registre apenas
melhorias relativas.

## Como ler os resultados

- Olhe o tempo por iteração em `analisar_lote`, não o tempo total do bench.
- O custo inclui alocação por linha (`String`), parse de `csv`, validação do
  domínio e normalização de ISBN; `rayon` só compensa lotes maiores, pois há
  overhead de divisão de trabalho.
- Para comparar uma otimização, rode `cargo bench` antes e depois mantendo
  perfil, compilador e carga da máquina iguais; para regressões em CI, compare
  as saídas do Criterion do mesmo commit-base, sem thresholds frágeis.
- O caminho de banco não é medido no benchmark; o custo relativo de inserção em
  lote é observado em testes de integração, não em promessas de latência.
