//! Validações compartilhadas pelos tipos de domínio.

use crate::erro::{ErroDominio, ErroValidacao};

/// Acumula erros de validação para devolver todos de uma vez ao cliente.
///
/// O padrão é validar todos os campos antes de construir o tipo de domínio,
/// para que o 422 liste cada problema encontrado no array `errors` do Problem
/// Details.
#[derive(Debug, Default)]
pub struct Validador {
    erros: Vec<ErroValidacao>,
}

impl Validador {
    /// Cria um validador vazio.
    pub fn novo() -> Self {
        Self::default()
    }

    /// Valida um texto obrigatório e devolve o valor sem espaços nas pontas.
    ///
    /// Mesmo com erro registrado o valor limpo é devolvido, porque o tipo de
    /// domínio só é construído quando [`Validador::concluir`] é chamado.
    pub fn texto(&mut self, campo: &'static str, valor: &str, maximo: usize) -> String {
        let limpo = valor.trim();
        if limpo.is_empty() {
            self.erros.push(ErroValidacao::novo(campo, "é obrigatório"));
        } else if limpo.chars().count() > maximo {
            self.erros.push(ErroValidacao::novo(
                campo,
                format!("deve ter no máximo {maximo} caracteres"),
            ));
        }
        limpo.to_owned()
    }

    /// Valida se um número está dentro do intervalo fechado `[minimo, maximo]`.
    pub fn intervalo(&mut self, campo: &'static str, valor: i64, minimo: i64, maximo: i64) {
        if !(minimo..=maximo).contains(&valor) {
            self.erros.push(ErroValidacao::novo(
                campo,
                format!("deve estar entre {minimo} e {maximo}"),
            ));
        }
    }

    /// Registra um erro de validação manualmente.
    pub fn erro(&mut self, campo: &'static str, mensagem: impl Into<String>) {
        self.erros.push(ErroValidacao::novo(campo, mensagem));
    }

    /// Devolve o valor construído ou todos os erros acumulados.
    pub fn concluir<T>(self, valor: T) -> Result<T, ErroDominio> {
        if self.erros.is_empty() {
            Ok(valor)
        } else {
            Err(ErroDominio::Validacao(self.erros))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Validador;

    #[test]
    fn texto_remove_espacos_e_rejeita_vazio() {
        let mut validador = Validador::novo();
        let valor = validador.texto("nome", "  Ana  ", 10);

        assert_eq!(valor, "Ana");
        assert!(validador.concluir(valor).is_ok());
    }

    #[test]
    fn texto_acumula_erros_de_obrigatorio_e_tamanho() {
        let mut validador = Validador::novo();
        validador.texto("nome", "   ", 10);
        validador.texto("titulo", "01234567890", 10);
        let erro = validador.concluir(()).expect_err("deveria falhar");

        assert_eq!(erro.to_string(), "dados inválidos");
    }

    #[test]
    fn intervalo_rejeita_valor_fora_da_faixa() {
        let mut validador = Validador::novo();
        validador.intervalo("ano", 1499, 1500, 2026);

        assert!(validador.concluir(()).is_err());
    }
}
