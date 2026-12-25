//! Validações compartilhadas pelos tipos de domínio.
//!
//! Duas ferramentas convivem aqui:
//!
//! - [`Validador`], para regras numéricas e de data que devolvem o valor já
//!   normalizado;
//! - as macros [`validar_campos!`] e [`validar_ou_erro!`], inspiradas no
//!   módulo 3 do curso, que acumulam todos os erros de campos simples em vez
//!   de parar no primeiro.
//!
//! Em ambos os casos o objetivo é o mesmo: devolver todos os problemas de uma
//! vez no array `errors` do Problem Details.

use crate::erro::{ErroDominio, ErroValidacao};

/// Valida um texto obrigatório com tamanho máximo.
///
/// Devolve o valor sem espaços nas pontas quando válido ou uma mensagem de
/// erro pronta para ser acumulada por [`validar_campos!`].
pub fn texto_obrigatorio(valor: &str, maximo: usize) -> Result<String, String> {
    let limpo = valor.trim();
    if limpo.is_empty() {
        return Err("é obrigatório".to_owned());
    }
    if limpo.chars().count() > maximo {
        return Err(format!("deve ter no máximo {maximo} caracteres"));
    }
    Ok(limpo.to_owned())
}

/// Valida um texto obrigatório descartando o valor normalizado.
pub fn validar_texto(valor: &str, maximo: usize) -> Result<(), String> {
    texto_obrigatorio(valor, maximo).map(|_| ())
}

/// Valida um texto opcional: vazio vira `None`, preenchido respeita o limite.
pub fn texto_opcional(valor: Option<&str>, maximo: usize) -> Result<Option<String>, String> {
    match valor.map(str::trim).filter(|texto| !texto.is_empty()) {
        None => Ok(None),
        Some(texto) if texto.chars().count() > maximo => {
            Err(format!("deve ter no máximo {maximo} caracteres"))
        }
        Some(texto) => Ok(Some(texto.to_owned())),
    }
}

/// Acumula resultados de validação de campos em uma lista de erros.
///
/// Recebe pares `"campo" => Result<(), String>` e devolve
/// `Vec<ErroValidacao>` com **todos** os erros, na ordem em que os campos
/// foram informados. O `Vec` é criado fora da repetição para não perder os
/// erros anteriores a cada iteração.
///
/// ```
/// use biblioteca_core::validar_campos;
///
/// let erros = validar_campos!(
///     "nome" => biblioteca_core::validacao::validar_texto("", 10),
///     "titulo" => biblioteca_core::validacao::validar_texto("ok", 10),
/// );
/// assert_eq!(erros.len(), 1);
/// assert_eq!(erros[0].campo, "nome");
/// ```
#[macro_export]
macro_rules! validar_campos {
    ($( $campo:literal => $validacao:expr ),+ $(,)?) => {{
        let mut erros: ::std::vec::Vec<$crate::erro::ErroValidacao> =
            ::std::vec::Vec::new();
        $(
            if let ::std::result::Result::Err(mensagem) = $validacao {
                erros.push($crate::erro::ErroValidacao::novo($campo, mensagem));
            }
        )+
        erros
    }};
}

/// Converte os erros de [`validar_campos!`] em `Result<(), ErroDominio>`.
///
/// Usa `$crate::` para achar a macro exportada na raiz do crate, mesmo quando
/// a chamada acontece em outro módulo.
#[macro_export]
macro_rules! validar_ou_erro {
    ($( $campo:literal => $validacao:expr ),+ $(,)?) => {{
        let erros = $crate::validar_campos!($( $campo => $validacao ),+);
        if erros.is_empty() {
            ::std::result::Result::Ok(())
        } else {
            ::std::result::Result::Err($crate::erro::ErroDominio::Validacao(erros))
        }
    }};
}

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
        if let Err(mensagem) = texto_obrigatorio(valor, maximo) {
            self.erros.push(ErroValidacao::novo(campo, mensagem));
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
    use super::{Validador, validar_texto};
    use crate::erro::ErroDominio;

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

    #[test]
    fn macro_acumula_todos_os_erros() {
        let resultado = validar_ou_erro!(
            "nome" => validar_texto("", 10),
            "titulo" => validar_texto("texto longo demais", 5),
            "isbn" => validar_texto("123", 10),
        );

        match resultado.expect_err("deve falhar") {
            ErroDominio::Validacao(erros) => {
                let campos: Vec<&str> = erros.iter().map(|erro| erro.campo.as_str()).collect();
                assert_eq!(campos, ["nome", "titulo"]);
            }
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }

    #[test]
    fn macro_aceita_virgula_final_e_campos_validos() {
        assert!(
            validar_ou_erro!(
                "nome" => validar_texto("Ana", 10),
            )
            .is_ok()
        );
    }
}
