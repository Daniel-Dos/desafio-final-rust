//! Empréstimo de um livro e regras de prazo.

use std::fmt;

use chrono::{DateTime, Duration, Utc};

use crate::erro::ErroDominio;
use crate::livro::LivroId;
use crate::validacao::Validador;

/// Tamanho máximo do nome do leitor.
pub const TAMANHO_MAXIMO_LEITOR: usize = 120;

/// Prazo máximo de devolução, em dias.
pub const PRAZO_MAXIMO_DIAS: i64 = 60;

/// Identificador de um empréstimo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EmprestimoId(i64);

impl EmprestimoId {
    /// Cria um identificador a partir do valor gravado no banco.
    pub fn novo(valor: i64) -> Self {
        Self(valor)
    }

    /// Devolve o valor numérico do identificador.
    pub fn valor(self) -> i64 {
        self.0
    }
}

impl From<i64> for EmprestimoId {
    fn from(valor: i64) -> Self {
        Self(valor)
    }
}

impl fmt::Display for EmprestimoId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Situação de um empréstimo, derivada de `devolvido_em`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusEmprestimo {
    /// Empréstimo em aberto.
    Ativo,
    /// Empréstimo já devolvido.
    Devolvido,
}

impl StatusEmprestimo {
    /// Deriva o status a partir da data de devolução.
    pub fn a_partir_de(devolvido_em: Option<DateTime<Utc>>) -> Self {
        match devolvido_em {
            Some(_) => Self::Devolvido,
            None => Self::Ativo,
        }
    }

    /// Representação textual usada na API.
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Ativo => "ativo",
            Self::Devolvido => "devolvido",
        }
    }
}

impl fmt::Display for StatusEmprestimo {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.como_str())
    }
}

/// Empréstimo já persistido, com o título do livro denormalizado para leitura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emprestimo {
    /// Identificador único.
    pub id: EmprestimoId,
    /// Livro emprestado.
    pub livro_id: LivroId,
    /// Título do livro no momento da consulta.
    pub livro_titulo: String,
    /// Nome de quem pegou o livro.
    pub leitor: String,
    /// Data do empréstimo.
    pub emprestado_em: DateTime<Utc>,
    /// Data prevista para devolução.
    pub devolucao_prevista: DateTime<Utc>,
    /// Data efetiva da devolução, quando houver.
    pub devolvido_em: Option<DateTime<Utc>>,
}

impl Emprestimo {
    /// Situação atual do empréstimo.
    pub fn status(&self) -> StatusEmprestimo {
        StatusEmprestimo::a_partir_de(self.devolvido_em)
    }

    /// Indica se o empréstimo ainda está em aberto.
    pub fn esta_ativo(&self) -> bool {
        self.devolvido_em.is_none()
    }
}

/// Dados aceitos para criar um empréstimo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovoEmprestimo {
    livro_id: LivroId,
    leitor: String,
    devolucao_prevista: DateTime<Utc>,
}

impl NovoEmprestimo {
    /// Valida leitor e prazo, considerando `agora` como referência.
    ///
    /// O prazo precisa estar no futuro e a no máximo
    /// [`PRAZO_MAXIMO_DIAS`] dias de distância.
    pub fn novo(
        livro_id: LivroId,
        leitor: &str,
        devolucao_prevista: DateTime<Utc>,
        agora: DateTime<Utc>,
    ) -> Result<Self, ErroDominio> {
        let mut validador = Validador::novo();
        let leitor = validador.texto("leitor", leitor, TAMANHO_MAXIMO_LEITOR);

        if devolucao_prevista <= agora {
            validador.erro("devolucaoPrevista", "deve estar no futuro");
        } else if devolucao_prevista > agora + Duration::days(PRAZO_MAXIMO_DIAS) {
            validador.erro(
                "devolucaoPrevista",
                format!("deve ser no máximo {PRAZO_MAXIMO_DIAS} dias à frente"),
            );
        }

        validador.concluir(Self {
            livro_id,
            leitor,
            devolucao_prevista,
        })
    }

    /// Livro a ser emprestado.
    pub fn livro_id(&self) -> LivroId {
        self.livro_id
    }

    /// Leitor validado.
    pub fn leitor(&self) -> &str {
        &self.leitor
    }

    /// Prazo de devolução validado.
    pub fn devolucao_prevista(&self) -> DateTime<Utc> {
        self.devolucao_prevista
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};

    use super::{NovoEmprestimo, PRAZO_MAXIMO_DIAS, StatusEmprestimo};
    use crate::erro::ErroDominio;
    use crate::livro::LivroId;

    fn agora() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 11, 12, 0, 0)
            .single()
            .expect("data válida")
    }

    #[test]
    fn aceita_prazo_dentro_do_limite() {
        let prazo = agora() + Duration::days(10);

        let emprestimo = NovoEmprestimo::novo(LivroId::novo(1), "Ana", prazo, agora())
            .expect("empréstimo válido");

        assert_eq!(emprestimo.leitor(), "Ana");
        assert_eq!(emprestimo.devolucao_prevista(), prazo);
    }

    #[test]
    fn rejeita_prazo_no_passado() {
        let prazo = agora() - Duration::days(1);
        let erro = NovoEmprestimo::novo(LivroId::novo(1), "Ana", prazo, agora())
            .expect_err("prazo no passado deve falhar");

        match erro {
            ErroDominio::Validacao(erros) => {
                assert_eq!(erros[0].campo, "devolucaoPrevista");
                assert_eq!(erros[0].mensagem, "deve estar no futuro");
            }
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }

    #[test]
    fn rejeita_prazo_acima_do_limite() {
        let prazo = agora() + Duration::days(PRAZO_MAXIMO_DIAS + 1);
        let erro = NovoEmprestimo::novo(LivroId::novo(1), "Ana", prazo, agora())
            .expect_err("prazo longo deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn aceita_prazo_exatamente_no_limite() {
        let prazo = agora() + Duration::days(PRAZO_MAXIMO_DIAS);

        assert!(NovoEmprestimo::novo(LivroId::novo(1), "Ana", prazo, agora()).is_ok());
    }

    #[test]
    fn rejeita_leitor_vazio() {
        let prazo = agora() + Duration::days(1);
        let erro = NovoEmprestimo::novo(LivroId::novo(1), " ", prazo, agora())
            .expect_err("leitor vazio deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn status_deriva_da_data_de_devolucao() {
        assert_eq!(StatusEmprestimo::a_partir_de(None), StatusEmprestimo::Ativo);
        assert_eq!(
            StatusEmprestimo::a_partir_de(Some(agora())),
            StatusEmprestimo::Devolvido
        );
        assert_eq!(StatusEmprestimo::Ativo.como_str(), "ativo");
        assert_eq!(StatusEmprestimo::Devolvido.to_string(), "devolvido");
    }
}
