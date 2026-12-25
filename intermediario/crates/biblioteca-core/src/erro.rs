//! Erros de domínio compartilhados pelas regras de negócio.

use std::fmt;

use thiserror::Error;

/// Erro de validação de um campo específico.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErroValidacao {
    /// Nome do campo inválido, em `camelCase`, como aparece no JSON.
    pub campo: String,
    /// Mensagem legível para o cliente.
    pub mensagem: String,
}

impl ErroValidacao {
    /// Cria um erro de validação para `campo`.
    pub fn novo(campo: impl Into<String>, mensagem: impl Into<String>) -> Self {
        Self {
            campo: campo.into(),
            mensagem: mensagem.into(),
        }
    }
}

/// Recurso do domínio referenciado por um identificador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recurso {
    /// Autor de livros.
    Autor,
    /// Livro do acervo.
    Livro,
    /// Empréstimo de um livro.
    Emprestimo,
    /// Usuário da biblioteca.
    Usuario,
}

impl Recurso {
    /// Nome do recurso em português, usado nas mensagens e no Problem Details.
    pub fn nome(self) -> &'static str {
        match self {
            Self::Autor => "autor",
            Self::Livro => "livro",
            Self::Emprestimo => "empréstimo",
            Self::Usuario => "usuário",
        }
    }
}

impl fmt::Display for Recurso {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.nome())
    }
}

/// Motivo de conflito de negócio (HTTP 409).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflito {
    /// Já existe outro livro com o mesmo ISBN.
    IsbnDuplicado,
    /// O autor ainda possui livros e não pode ser removido.
    AutorComLivros,
    /// O livro possui empréstimos e não pode ser removido.
    LivroComEmprestimos,
    /// O livro já está emprestado para outra pessoa.
    LivroIndisponivel,
    /// O empréstimo informado já foi devolvido.
    EmprestimoJaDevolvido,
    /// Já existe um usuário com o mesmo login.
    UsuarioDuplicado,
}

impl Conflito {
    /// Código estável usado no campo `type` do Problem Details.
    pub fn codigo(self) -> &'static str {
        match self {
            Self::IsbnDuplicado => "isbn-duplicado",
            Self::AutorComLivros => "autor-com-livros",
            Self::LivroComEmprestimos => "livro-com-emprestimos",
            Self::LivroIndisponivel => "livro-indisponivel",
            Self::EmprestimoJaDevolvido => "emprestimo-ja-devolvido",
            Self::UsuarioDuplicado => "usuario-duplicado",
        }
    }
}

impl fmt::Display for Conflito {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mensagem = match self {
            Self::IsbnDuplicado => "já existe um livro com este ISBN",
            Self::AutorComLivros => "o autor possui livros e não pode ser removido",
            Self::LivroComEmprestimos => "o livro possui empréstimos e não pode ser removido",
            Self::LivroIndisponivel => "o livro já possui um empréstimo ativo",
            Self::EmprestimoJaDevolvido => "o empréstimo já foi devolvido",
            Self::UsuarioDuplicado => "já existe um usuário com este login",
        };
        formatter.write_str(mensagem)
    }
}

/// Erro de negócio do domínio.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErroDominio {
    /// Uma ou mais regras de validação falharam.
    #[error("dados inválidos")]
    Validacao(Vec<ErroValidacao>),
    /// O recurso não existe.
    #[error("{recurso} {id} não encontrado")]
    NaoEncontrado {
        /// Recurso consultado.
        recurso: Recurso,
        /// Identificador consultado.
        id: i64,
    },
    /// A operação conflita com o estado atual do acervo.
    #[error("conflito: {0}")]
    Conflito(Conflito),
}

impl ErroDominio {
    /// Cria um erro de validação com um único campo.
    pub fn validacao(campo: impl Into<String>, mensagem: impl Into<String>) -> Self {
        Self::Validacao(vec![ErroValidacao::novo(campo, mensagem)])
    }

    /// Cria um erro de recurso não encontrado.
    pub fn nao_encontrado(recurso: Recurso, id: i64) -> Self {
        Self::NaoEncontrado { recurso, id }
    }

    /// Cria um erro de conflito de negócio.
    pub fn conflito(conflito: Conflito) -> Self {
        Self::Conflito(conflito)
    }
}

impl From<ErroValidacao> for ErroDominio {
    fn from(erro: ErroValidacao) -> Self {
        Self::Validacao(vec![erro])
    }
}

#[cfg(test)]
mod tests {
    use super::{Conflito, ErroDominio, ErroValidacao, Recurso};

    #[test]
    fn erro_de_validacao_expoe_campo_e_mensagem() {
        let erro = ErroValidacao::novo("nome", "é obrigatório");

        assert_eq!(erro.campo, "nome");
        assert_eq!(erro.mensagem, "é obrigatório");
    }

    #[test]
    fn conflito_tem_codigo_estavel() {
        assert_eq!(Conflito::LivroIndisponivel.codigo(), "livro-indisponivel");
    }

    #[test]
    fn nao_encontrado_formata_recurso() {
        let erro = ErroDominio::nao_encontrado(Recurso::Livro, 7);

        assert_eq!(erro.to_string(), "livro 7 não encontrado");
    }
}
