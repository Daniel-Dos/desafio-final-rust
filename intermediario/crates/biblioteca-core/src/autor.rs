//! Autor de livros do acervo.

use std::fmt;

use crate::erro::ErroDominio;
use crate::validar_ou_erro;

/// Tamanho máximo do nome de um autor.
pub const TAMANHO_MAXIMO_NOME: usize = 120;

/// Identificador de um autor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AutorId(i64);

impl AutorId {
    /// Cria um identificador a partir do valor gravado no banco.
    pub fn novo(valor: i64) -> Self {
        Self(valor)
    }

    /// Devolve o valor numérico do identificador.
    pub fn valor(self) -> i64 {
        self.0
    }
}

impl From<i64> for AutorId {
    fn from(valor: i64) -> Self {
        Self(valor)
    }
}

impl fmt::Display for AutorId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Autor já persistido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Autor {
    /// Identificador único.
    pub id: AutorId,
    /// Nome do autor, sem espaços nas pontas.
    pub nome: String,
}

/// Dados aceitos para criar um autor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovoAutor {
    nome: String,
}

impl NovoAutor {
    /// Valida e normaliza os dados de um novo autor.
    pub fn novo(nome: &str) -> Result<Self, ErroDominio> {
        validar_ou_erro!("nome" => crate::validacao::validar_texto(nome, TAMANHO_MAXIMO_NOME))?;
        let nome = nome.trim().to_owned();
        Ok(Self { nome })
    }

    /// Nome já validado e sem espaços nas pontas.
    pub fn nome(&self) -> &str {
        &self.nome
    }
}

#[cfg(test)]
mod tests {
    use super::{NovoAutor, TAMANHO_MAXIMO_NOME};
    use crate::erro::ErroDominio;

    #[test]
    fn normaliza_nome_com_espacos() {
        let autor = NovoAutor::novo("  Machado de Assis  ").expect("autor válido");

        assert_eq!(autor.nome(), "Machado de Assis");
    }

    #[test]
    fn rejeita_nome_vazio() {
        let erro = NovoAutor::novo("   ").expect_err("nome vazio deve falhar");

        match erro {
            ErroDominio::Validacao(erros) => {
                assert_eq!(erros.len(), 1);
                assert_eq!(erros[0].campo, "nome");
                assert_eq!(erros[0].mensagem, "é obrigatório");
            }
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }

    #[test]
    fn rejeita_nome_acima_do_limite() {
        let nome = "a".repeat(TAMANHO_MAXIMO_NOME + 1);
        let erro = NovoAutor::novo(&nome).expect_err("nome longo deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn aceita_nome_no_limite() {
        let nome = "a".repeat(TAMANHO_MAXIMO_NOME);

        assert!(NovoAutor::novo(&nome).is_ok());
    }
}
