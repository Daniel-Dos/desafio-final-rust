//! Livro do acervo e regras de disponibilidade.

use std::fmt;

use crate::autor::AutorId;
use crate::erro::ErroDominio;
use crate::validacao::Validador;

/// Tamanho máximo do título de um livro.
pub const TAMANHO_MAXIMO_TITULO: usize = 200;

/// Menor ano de publicação aceito.
pub const ANO_MINIMO: i32 = 1500;

/// Identificador de um livro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LivroId(i64);

impl LivroId {
    /// Cria um identificador a partir do valor gravado no banco.
    pub fn novo(valor: i64) -> Self {
        Self(valor)
    }

    /// Devolve o valor numérico do identificador.
    pub fn valor(self) -> i64 {
        self.0
    }
}

impl From<i64> for LivroId {
    fn from(valor: i64) -> Self {
        Self(valor)
    }
}

impl fmt::Display for LivroId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Livro já persistido.
///
/// `disponivel` não é uma coluna: é derivado da ausência de empréstimo ativo e
/// preenchido pela camada de consulta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Livro {
    /// Identificador único.
    pub id: LivroId,
    /// Título sem espaços nas pontas.
    pub titulo: String,
    /// ISBN apenas com dígitos.
    pub isbn: String,
    /// Ano de publicação.
    pub ano: i32,
    /// Autor do livro.
    pub autor_id: AutorId,
    /// Indica se o livro pode ser emprestado agora.
    pub disponivel: bool,
}

/// Dados aceitos para criar um livro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovoLivro {
    titulo: String,
    isbn: String,
    ano: i32,
    autor_id: AutorId,
}

impl NovoLivro {
    /// Valida e normaliza os dados de um novo livro.
    pub fn novo(
        titulo: &str,
        isbn: &str,
        ano: i32,
        autor_id: AutorId,
        ano_atual: i32,
    ) -> Result<Self, ErroDominio> {
        let mut validador = Validador::novo();
        let titulo = validador.texto("titulo", titulo, TAMANHO_MAXIMO_TITULO);
        let isbn = validar_isbn(&mut validador, isbn);
        validador.intervalo(
            "ano",
            i64::from(ano),
            i64::from(ANO_MINIMO),
            i64::from(ano_atual),
        );
        validador.concluir(Self {
            titulo,
            isbn,
            ano,
            autor_id,
        })
    }

    /// Título validado.
    pub fn titulo(&self) -> &str {
        &self.titulo
    }

    /// ISBN normalizado, apenas com dígitos.
    pub fn isbn(&self) -> &str {
        &self.isbn
    }

    /// Ano de publicação.
    pub fn ano(&self) -> i32 {
        self.ano
    }

    /// Autor informado.
    pub fn autor_id(&self) -> AutorId {
        self.autor_id
    }
}

/// Dados aceitos para substituir um livro existente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtualizarLivro {
    titulo: String,
    isbn: String,
    ano: i32,
    autor_id: AutorId,
}

impl AtualizarLivro {
    /// Valida e normaliza os dados de atualização de um livro.
    pub fn novo(
        titulo: &str,
        isbn: &str,
        ano: i32,
        autor_id: AutorId,
        ano_atual: i32,
    ) -> Result<Self, ErroDominio> {
        let mut validador = Validador::novo();
        let titulo = validador.texto("titulo", titulo, TAMANHO_MAXIMO_TITULO);
        let isbn = validar_isbn(&mut validador, isbn);
        validador.intervalo(
            "ano",
            i64::from(ano),
            i64::from(ANO_MINIMO),
            i64::from(ano_atual),
        );
        validador.concluir(Self {
            titulo,
            isbn,
            ano,
            autor_id,
        })
    }

    /// Título validado.
    pub fn titulo(&self) -> &str {
        &self.titulo
    }

    /// ISBN normalizado, apenas com dígitos.
    pub fn isbn(&self) -> &str {
        &self.isbn
    }

    /// Ano de publicação.
    pub fn ano(&self) -> i32 {
        self.ano
    }

    /// Autor informado.
    pub fn autor_id(&self) -> AutorId {
        self.autor_id
    }
}

/// Remove hífens e espaços e exige 10 ou 13 dígitos.
///
/// O contrato do desafio pede apenas dígitos, então o `X` do dígito
/// verificador de ISBN-10 é recusado de propósito.
fn validar_isbn(validador: &mut Validador, isbn: &str) -> String {
    let normalizado: String = isbn
        .chars()
        .filter(|caractere| *caractere != '-' && !caractere.is_whitespace())
        .collect();

    if normalizado.is_empty() {
        validador.erro("isbn", "é obrigatório");
    } else if !normalizado
        .chars()
        .all(|caractere| caractere.is_ascii_digit())
    {
        validador.erro("isbn", "deve conter apenas dígitos, hífens ou espaços");
    } else if !matches!(normalizado.len(), 10 | 13) {
        validador.erro("isbn", "deve conter 10 ou 13 dígitos");
    }

    normalizado
}

#[cfg(test)]
mod tests {
    use super::{ANO_MINIMO, AtualizarLivro, NovoLivro, TAMANHO_MAXIMO_TITULO};
    use crate::autor::AutorId;
    use crate::erro::ErroDominio;

    const ANO_ATUAL: i32 = 2026;

    fn autor_id() -> AutorId {
        AutorId::novo(1)
    }

    #[test]
    fn normaliza_titulo_e_isbn() {
        let livro = NovoLivro::novo(
            "  Dom Casmurro ",
            "978-85-359-1066-3",
            1899,
            autor_id(),
            ANO_ATUAL,
        )
        .expect("livro válido");

        assert_eq!(livro.titulo(), "Dom Casmurro");
        assert_eq!(livro.isbn(), "9788535910663");
    }

    #[test]
    fn aceita_isbn_de_10_digitos() {
        let livro = NovoLivro::novo("Livro", "1234567890", 2000, autor_id(), ANO_ATUAL)
            .expect("isbn de 10 dígitos");

        assert_eq!(livro.isbn(), "1234567890");
    }

    #[test]
    fn rejeita_isbn_com_tamanho_invalido() {
        let erro = NovoLivro::novo("Livro", "12345", 2000, autor_id(), ANO_ATUAL)
            .expect_err("isbn curto deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn rejeita_isbn_com_letras() {
        let erro = NovoLivro::novo("Livro", "123456789X", 2000, autor_id(), ANO_ATUAL)
            .expect_err("isbn com letra deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn acumula_erros_de_todos_os_campos() {
        let erro = NovoLivro::novo("", "abc", ANO_MINIMO - 1, autor_id(), ANO_ATUAL)
            .expect_err("todos os campos inválidos");

        match erro {
            ErroDominio::Validacao(erros) => {
                let campos: Vec<&str> = erros.iter().map(|erro| erro.campo.as_str()).collect();
                assert_eq!(campos, ["titulo", "isbn", "ano"]);
            }
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }

    #[test]
    fn rejeita_ano_no_futuro() {
        let erro = NovoLivro::novo("Livro", "1234567890", ANO_ATUAL + 1, autor_id(), ANO_ATUAL)
            .expect_err("ano futuro deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn aceita_titulo_no_limite() {
        let titulo = "a".repeat(TAMANHO_MAXIMO_TITULO);
        let livro = NovoLivro::novo(&titulo, "1234567890", 2000, autor_id(), ANO_ATUAL)
            .expect("título no limite");

        assert_eq!(livro.titulo().len(), TAMANHO_MAXIMO_TITULO);
    }

    #[test]
    fn atualizacao_segue_as_mesmas_regras() {
        let erro = AtualizarLivro::novo(" ", "123", 1400, autor_id(), ANO_ATUAL)
            .expect_err("atualização inválida");

        match erro {
            ErroDominio::Validacao(erros) => assert_eq!(erros.len(), 3),
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }
}
