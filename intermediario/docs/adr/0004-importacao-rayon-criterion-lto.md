# ADR 0004 — Importação paralela com rayon, benchmark Criterion e LTO

- **Status**: aceito
- **Data**: 2026-12-18

## Contexto

A importação de CSV pode trazer milhares de linhas; parse e validação são
CPU-bound e não devem bloquear o runtime async. Também é preciso medir o
caminho de forma reproduzível e gerar binário de release enxuto.

## Decisão

- `rayon` no `analisar_lote` para validar linhas em paralelo preservando a
  ordem dos erros no relatório.
- Inserção em blocos de 500 com `QueryBuilder` e `ON CONFLICT DO NOTHING
  RETURNING isbn` na mesma transação da auditoria.
- `criterion` no benchmark `benches/importacao.rs` com 20 000 linhas sintéticas.
- Perfil de release com `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`;
  `bench` herda release com `debug = true`.

## Consequências

**Positivas**

- Melhor uso de CPU em lotes grandes sem bloquear o executor Tokio.
- Baseline de benchmark estável para comparar mudanças localmente.
- Binário menor e com otimizações entre crates.

**Negativas**

- `rayon` adiciona overhead para lotes pequenos; o limite de corpo da rota
  (16 MiB) e o volume esperado justificam a paralelização.
- LTO thin aumenta um pouco o tempo de build de release.

## Alternativas descartadas

- **`spawn_blocking` por linha**: excesso de tarefas e coordenação.
- **Sem benchmark**: decisões de performance baseadas em intuição.
- **`lto = "fat"`**: ganho marginal sobre thin com custo de build maior.
