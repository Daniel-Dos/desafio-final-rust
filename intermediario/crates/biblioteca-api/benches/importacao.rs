//! Benchmark do pipeline de parse e validação da importação CSV.

use biblioteca_api::import::analisar_lote;
use criterion::{Criterion, criterion_group, criterion_main};

fn lote_exemplo(linhas: usize) -> String {
    let mut csv = String::from("titulo,isbn,ano,autorId\n");
    for indice in 0..linhas {
        csv.push_str(&format!(
            "Livro de Importação {indice},978-85-359-{:04}-{} ,{},1\n",
            indice % 10000,
            (indice + 1) % 10,
            1990 + (indice % 30)
        ));
    }
    csv
}

fn bench_importacao(criterio: &mut Criterion) {
    let csv = lote_exemplo(20_000);
    criterio.bench_function("importacao_20k_linhas", |bencher| {
        bencher.iter(|| analisar_lote(std::hint::black_box(&csv), 2026));
    });
}

criterion_group!(benches, bench_importacao);
criterion_main!(benches);
