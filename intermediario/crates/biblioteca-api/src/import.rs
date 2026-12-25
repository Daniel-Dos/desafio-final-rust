//! Pipeline de importação CSV de livros, com validação paralela via `rayon`.

use std::collections::HashSet;

use biblioteca_core::autor::AutorId;
use biblioteca_core::erro::ErroDominio;
use biblioteca_core::livro::NovoLivro;
use rayon::prelude::*;

use crate::dto::importacao::ErroImportacaoResponse;

/// Cabeçalho aceito no CSV de importação.
pub const CABECALHO_ESPERADO: [&str; 4] = ["titulo", "isbn", "ano", "autorId"];

/// Linha já parseada pelo CSV, mantendo o registro emprestado na validação.
type LinhaCsv = Result<(usize, csv::StringRecord), ErroImportacaoResponse>;

/// Resultado do parse e da validação do lote, antes de tocar no banco.
#[derive(Debug)]
pub struct LoteAnalisado {
    /// Total de linhas de dados lidas.
    pub total_linhas: usize,
    /// Livros válidos prontos para inserção, com a linha original.
    pub aceitos: Vec<(usize, NovoLivro)>,
    /// Linhas recusadas na validação ou por ISBN repetido no próprio lote.
    pub erros: Vec<ErroImportacaoResponse>,
}

/// Analisa o CSV completo: cabeçalho, parse das linhas e validação do domínio.
///
/// Devolve `Err` apenas para problemas estruturais do arquivo (cabeçalho
/// inválido ou CSV malformado). Linhas com dados inválidos entram em `erros`
/// sem interromper o restante do lote.
pub fn analisar_lote(conteudo: &str, ano_atual: i32) -> Result<LoteAnalisado, String> {
    let mut leitor = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(conteudo.as_bytes());

    let mut registros = leitor.records();

    let Some(cabecalho) = registros.next() else {
        return Err("CSV vazio: cabeçalho titulo,isbn,ano,autorId esperado".to_owned());
    };
    let cabecalho = cabecalho.map_err(|erro| format!("CSV inválido no cabeçalho: {erro}"))?;
    let campos_cabecalho: Vec<&str> = cabecalho.iter().collect();
    if campos_cabecalho != CABECALHO_ESPERADO {
        return Err(format!(
            "cabeçalho inválido: esperado titulo,isbn,ano,autorId; recebido {}",
            campos_cabecalho.join(",")
        ));
    }

    let mut linhas: Vec<LinhaCsv> = Vec::with_capacity(1024);
    let mut numero_linha = 1;
    for registro in registros {
        numero_linha += 1;
        match registro {
            Ok(linha) => {
                if linha.len() != 4 {
                    linhas.push(Err(ErroImportacaoResponse {
                        linha: numero_linha,
                        motivo: format!(
                            "esperado 4 colunas (titulo,isbn,ano,autorId); recebido {}",
                            linha.len()
                        ),
                    }));
                } else {
                    linhas.push(Ok((numero_linha, linha)));
                }
            }
            Err(erro) => {
                linhas.push(Err(ErroImportacaoResponse {
                    linha: numero_linha,
                    motivo: format!("linha CSV inválida: {erro}"),
                }));
            }
        }
    }

    let total_linhas = linhas.len();

    let resultados: Vec<Result<(usize, NovoLivro), ErroImportacaoResponse>> = linhas
        .into_par_iter()
        .map(|resultado| match resultado {
            Err(erro) => Err(erro),
            Ok((numero, linha)) => {
                let titulo = linha.get(0).unwrap_or_default();
                let isbn = linha.get(1).unwrap_or_default();
                let ano_texto = linha.get(2).unwrap_or_default();
                let autor_texto = linha.get(3).unwrap_or_default();
                let ano = match ano_texto.parse::<i32>() {
                    Ok(ano) => ano,
                    Err(_) => {
                        return Err(ErroImportacaoResponse {
                            linha: numero,
                            motivo: "ano: deve ser um número inteiro".to_owned(),
                        });
                    }
                };
                let autor_id = match autor_texto.parse::<i64>() {
                    Ok(autor_id) if autor_id > 0 => autor_id,
                    _ => {
                        return Err(ErroImportacaoResponse {
                            linha: numero,
                            motivo: "autorId: deve ser um inteiro positivo".to_owned(),
                        });
                    }
                };

                match NovoLivro::novo(titulo, isbn, ano, AutorId::novo(autor_id), ano_atual) {
                    Ok(livro) => Ok((numero, livro)),
                    Err(erro) => Err(ErroImportacaoResponse {
                        linha: numero,
                        motivo: descrever_erro(&erro),
                    }),
                }
            }
        })
        .collect();

    let mut aceitos = Vec::with_capacity(resultados.len());
    let mut erros = Vec::new();
    let mut isbns_no_lote: HashSet<String> = HashSet::with_capacity(resultados.len());

    for resultado in resultados {
        match resultado {
            Ok((numero, livro)) => {
                if !isbns_no_lote.insert(livro.isbn().to_owned()) {
                    erros.push(ErroImportacaoResponse {
                        linha: numero,
                        motivo: "isbn: duplicado no próprio lote".to_owned(),
                    });
                } else {
                    aceitos.push((numero, livro));
                }
            }
            Err(erro) => erros.push(erro),
        }
    }

    erros.sort_by_key(|erro| erro.linha);

    Ok(LoteAnalisado {
        total_linhas,
        aceitos,
        erros,
    })
}

/// Junta todos os erros de validação em uma única frase legível.
fn descrever_erro(erro: &ErroDominio) -> String {
    match erro {
        ErroDominio::Validacao(erros) => erros
            .iter()
            .map(|erro| format!("{}: {}", erro.campo, erro.mensagem))
            .collect::<Vec<_>>()
            .join("; "),
        outro => outro.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::analisar_lote;

    #[test]
    fn rejeita_cabecalho_errado() {
        let erro =
            analisar_lote("titulo,isbn\nLivro,1234567890\n", 2026).expect_err("cabeçalho inválido");
        assert!(erro.contains("cabeçalho inválido"));
    }

    #[test]
    fn separa_validos_de_invalidos_sem_abortar() {
        let csv = "titulo,isbn,ano,autorId\n\
                   Dom Casmurro,978-85-359-1066-3,1899,1\n\
                   ,123,1400,1\n\
                   Outro Livro,978-85-359-1066-3,2000,1\n\
                   Terceiro,1234567890,2000,1\n";
        let lote = analisar_lote(csv, 2026).expect("csv válido");

        assert_eq!(lote.total_linhas, 4);
        assert_eq!(lote.aceitos.len(), 2);
        assert_eq!(lote.erros.len(), 2);
        assert_eq!(lote.erros[0].linha, 3);
        assert_eq!(lote.erros[1].linha, 4);
        assert!(lote.erros[1].motivo.contains("duplicado"));
    }

    #[test]
    fn normaliza_campos_e_aceita_csv_com_aspas() {
        let csv = "titulo,isbn,ano,autorId\n\"Livro, com vírgula\",978-85-359-1066-3,2000,7\n";
        let lote = analisar_lote(csv, 2026).expect("csv válido");

        assert_eq!(lote.aceitos.len(), 1);
        assert_eq!(lote.aceitos[0].1.titulo(), "Livro, com vírgula");
        assert_eq!(lote.aceitos[0].1.isbn(), "9788535910663");
    }
}
