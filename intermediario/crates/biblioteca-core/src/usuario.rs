//! Usuários da API e papéis de autorização.

use std::fmt;
use std::str::FromStr;

use crate::erro::ErroDominio;
use crate::validacao::texto_obrigatorio;
use crate::validar_ou_erro;

/// Tamanho mínimo do login de um usuário.
pub const TAMANHO_MINIMO_USUARIO: usize = 3;
/// Tamanho máximo do login de um usuário.
pub const TAMANHO_MAXIMO_USUARIO: usize = 60;
/// Tamanho mínimo da senha em texto puro.
pub const TAMANHO_MINIMO_SENHA: usize = 12;
/// Tamanho máximo da senha em texto puro.
pub const TAMANHO_MAXIMO_SENHA: usize = 128;

/// Papel de um usuário na API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Papel {
    /// Administra usuários e consulta a auditoria; pode todo o restante.
    Admin,
    /// Gerencia autores, livros, empréstimos e importação.
    Bibliotecario,
    /// Apenas consulta a biblioteca.
    Leitor,
}

impl Papel {
    /// Representação textual estável usada no banco e no JWT.
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Bibliotecario => "bibliotecario",
            Self::Leitor => "leitor",
        }
    }

    /// Indica se o papel pode criar, alterar ou remover recursos da biblioteca.
    pub fn gerencia_catalogo(self) -> bool {
        matches!(self, Self::Admin | Self::Bibliotecario)
    }

    /// Indica se o papel pode gerenciar usuários e ler a auditoria.
    pub fn administra(self) -> bool {
        matches!(self, Self::Admin)
    }
}

impl fmt::Display for Papel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.como_str())
    }
}

impl FromStr for Papel {
    type Err = String;

    fn from_str(valor: &str) -> Result<Self, Self::Err> {
        match valor {
            "admin" => Ok(Self::Admin),
            "bibliotecario" => Ok(Self::Bibliotecario),
            "leitor" => Ok(Self::Leitor),
            outro => Err(format!(
                "papel inválido: {outro}; use admin, bibliotecario ou leitor"
            )),
        }
    }
}

/// Identificador de um usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UsuarioId(i64);

impl UsuarioId {
    /// Cria um identificador a partir do valor gravado no banco.
    pub fn novo(valor: i64) -> Self {
        Self(valor)
    }

    /// Devolve o valor numérico do identificador.
    pub fn valor(self) -> i64 {
        self.0
    }
}

impl From<i64> for UsuarioId {
    fn from(valor: i64) -> Self {
        Self::novo(valor)
    }
}

impl fmt::Display for UsuarioId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Usuário já persistido, sem dados de credencial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Usuario {
    /// Identificador único.
    pub id: UsuarioId,
    /// Login usado no `POST /auth/login`.
    pub usuario: String,
    /// Papel que define o que o usuário pode fazer.
    pub papel: Papel,
}

/// Dados aceitos para criar um usuário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NovoUsuario {
    usuario: String,
    senha: String,
    papel: Papel,
}

impl NovoUsuario {
    /// Valida login e senha de um novo usuário.
    ///
    /// O login aceita letras minúsculas, dígitos, ponto, hífen e sublinhado.
    /// A senha precisa ter entre 12 e 128 caracteres; a política de hash fica
    /// na camada de aplicação.
    pub fn novo(usuario: &str, senha: &str, papel: Papel) -> Result<Self, ErroDominio> {
        validar_ou_erro!(
            "usuario" => validar_usuario(usuario),
            "senha" => validar_senha(senha),
        )?;

        let usuario = texto_obrigatorio(usuario, TAMANHO_MAXIMO_USUARIO).unwrap_or_default();
        Ok(Self {
            usuario,
            senha: senha.to_owned(),
            papel,
        })
    }

    /// Login validado.
    pub fn usuario(&self) -> &str {
        &self.usuario
    }

    /// Senha em texto puro, usada apenas para gerar o hash.
    pub fn senha(&self) -> &str {
        &self.senha
    }

    /// Papel atribuído ao usuário.
    pub fn papel(&self) -> Papel {
        self.papel
    }
}

/// Valida o formato do login.
fn validar_usuario(usuario: &str) -> Result<(), String> {
    let limpo = texto_obrigatorio(usuario, TAMANHO_MAXIMO_USUARIO)?;
    if limpo.chars().count() < TAMANHO_MINIMO_USUARIO {
        return Err(format!(
            "deve ter entre {TAMANHO_MINIMO_USUARIO} e {TAMANHO_MAXIMO_USUARIO} caracteres"
        ));
    }
    if !limpo.chars().all(|caractere| {
        caractere.is_ascii_lowercase()
            || caractere.is_ascii_digit()
            || matches!(caractere, '.' | '_' | '-')
    }) {
        return Err(
            "deve conter apenas letras minúsculas, dígitos, ponto, hífen ou sublinhado".to_owned(),
        );
    }
    Ok(())
}

/// Valida o tamanho da senha (sem trim: espaços fazem parte da senha).
fn validar_senha(senha: &str) -> Result<(), String> {
    let tamanho = senha.chars().count();
    if !(TAMANHO_MINIMO_SENHA..=TAMANHO_MAXIMO_SENHA).contains(&tamanho) {
        return Err(format!(
            "deve ter entre {TAMANHO_MINIMO_SENHA} e {TAMANHO_MAXIMO_SENHA} caracteres"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{NovoUsuario, Papel};
    use crate::erro::ErroDominio;
    use crate::validacao::validar_texto;
    use crate::validar_ou_erro;

    #[test]
    fn papel_converte_ida_e_volta() {
        for papel in [Papel::Admin, Papel::Bibliotecario, Papel::Leitor] {
            assert_eq!(papel.como_str().parse::<Papel>(), Ok(papel));
        }
        assert!(Papel::Admin.administra());
        assert!(!Papel::Leitor.gerencia_catalogo());
        assert!(Papel::Bibliotecario.gerencia_catalogo());
    }

    #[test]
    fn aceita_usuario_e_senha_validos() {
        let novo = NovoUsuario::novo("ana.silva", "senha-forte-123", Papel::Leitor)
            .expect("usuário válido");

        assert_eq!(novo.usuario(), "ana.silva");
        assert_eq!(novo.papel(), Papel::Leitor);
        assert_eq!(novo.senha(), "senha-forte-123");
    }

    #[test]
    fn acumula_erros_de_usuario_e_senha() {
        let erro = NovoUsuario::novo("A", "curta", Papel::Admin).expect_err("deve falhar");

        match erro {
            ErroDominio::Validacao(erros) => {
                let campos: Vec<&str> = erros.iter().map(|erro| erro.campo.as_str()).collect();
                assert_eq!(campos, ["usuario", "senha"]);
            }
            outro => panic!("erro inesperado: {outro:?}"),
        }
    }

    #[test]
    fn rejeita_usuario_com_caracteres_invalidos() {
        let erro = NovoUsuario::novo("ana silva", "senha-forte-123", Papel::Leitor)
            .expect_err("espaço no login deve falhar");

        assert!(matches!(erro, ErroDominio::Validacao(_)));
    }

    #[test]
    fn macro_rejeita_texto_longo() {
        assert!(validar_ou_erro!("campo" => validar_texto("01234567890", 10)).is_err());
    }
}
