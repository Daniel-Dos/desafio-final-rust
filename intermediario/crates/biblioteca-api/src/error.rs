//! Conversão de erros em respostas HTTP no formato Problem Details (RFC 9457).

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use biblioteca_core::erro::{Conflito, ErroDominio, ErroValidacao, Recurso};
use serde::Serialize;
use tracing::error;

use crate::service::ErroServico;

/// Prefixo dos tipos de problema publicados pela API.
const BASE_PROBLEMA: &str = "https://lets-rust.dev/problemas";

/// Erro da camada HTTP, sempre serializado como Problem Details.
#[derive(Debug)]
pub enum ApiError {
    /// Regra de negócio violada (422).
    Validacao(Vec<ErroValidacao>),
    /// Recurso inexistente (404).
    NaoEncontrado {
        /// Recurso consultado.
        recurso: Recurso,
        /// Identificador consultado.
        id: i64,
    },
    /// Conflito com o estado atual (409).
    Conflito(Conflito),
    /// Requisição malformada (400).
    RequisicaoInvalida {
        /// Código estável do problema.
        codigo: &'static str,
        /// Detalhe legível.
        detalhe: String,
    },
    /// Credencial ou token inválido (401).
    NaoAutenticado {
        /// Código estável do problema.
        codigo: &'static str,
        /// Detalhe legível.
        detalhe: String,
    },
    /// Autenticado, mas sem permissão para a rota (403).
    Proibido {
        /// Detalhe legível.
        detalhe: String,
    },
    /// `Content-Type` diferente do esperado (415).
    MidiaNaoSuportada {
        /// Tipo esperado aceito pela rota.
        esperado: String,
    },
    /// Rota inexistente (404).
    RotaNaoEncontrada,
    /// Dependência indisponível (503), sem detalhe interno.
    Indisponivel,
    /// Falha inesperada (500), sem vazar detalhes internos.
    Interno {
        /// Detalhe mantido apenas para log.
        detalhe: String,
    },
}

impl ApiError {
    /// Erro 400 para path, query ou corpo inválido.
    pub fn requisicao_invalida(detalhe: impl Into<String>) -> Self {
        Self::RequisicaoInvalida {
            codigo: "requisicao-invalida",
            detalhe: detalhe.into(),
        }
    }

    /// Erro 401 para token ou credencial inválida.
    pub fn nao_autenticado(codigo: &'static str, detalhe: impl Into<String>) -> Self {
        Self::NaoAutenticado {
            codigo,
            detalhe: detalhe.into(),
        }
    }

    /// Erro 403 para usuário autenticado sem permissão.
    pub fn proibido() -> Self {
        Self::Proibido {
            detalhe: "o papel do usuário não permite esta operação".to_owned(),
        }
    }

    /// Erro 500 que mantém o detalhe apenas no log.
    pub fn interno(erro: impl std::fmt::Display) -> Self {
        Self::Interno {
            detalhe: erro.to_string(),
        }
    }

    /// Erro 404 quando nenhuma rota casa com o caminho.
    pub fn rota_nao_encontrada() -> Self {
        Self::RotaNaoEncontrada
    }

    /// Erro 415 com o tipo esperado pela rota.
    pub fn midia_nao_suportada(esperado: impl Into<String>) -> Self {
        Self::MidiaNaoSuportada {
            esperado: esperado.into(),
        }
    }

    /// Converte a rejeição do extrator JSON em erro da API.
    ///
    /// JSON malformado ou com tipos errados vira 400; ausência de
    /// `Content-Type: application/json` vira 415.
    pub fn de_rejeicao_json(rejeicao: JsonRejection) -> Self {
        if rejeicao.status() == StatusCode::UNSUPPORTED_MEDIA_TYPE {
            Self::MidiaNaoSuportada {
                esperado: "application/json".to_owned(),
            }
        } else {
            Self::RequisicaoInvalida {
                codigo: "json-invalido",
                detalhe: rejeicao.body_text(),
            }
        }
    }

    /// Status, código, título, detalhe e erros de campo do problema.
    fn problema(
        &self,
    ) -> (
        StatusCode,
        &'static str,
        &'static str,
        String,
        Vec<CampoProblema>,
    ) {
        match self {
            Self::Validacao(erros) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "dados-invalidos",
                "Dados inválidos",
                "uma ou mais regras de validação falharam".to_owned(),
                erros
                    .iter()
                    .map(|erro| CampoProblema {
                        campo: erro.campo.clone(),
                        mensagem: erro.mensagem.clone(),
                    })
                    .collect(),
            ),
            Self::NaoEncontrado { recurso, id } => (
                StatusCode::NOT_FOUND,
                "recurso-nao-encontrado",
                "Recurso não encontrado",
                format!("{recurso} {id} não encontrado"),
                Vec::new(),
            ),
            Self::Conflito(conflito) => (
                StatusCode::CONFLICT,
                conflito.codigo(),
                "Conflito de estado",
                conflito.to_string(),
                Vec::new(),
            ),
            Self::RequisicaoInvalida { codigo, detalhe } => (
                StatusCode::BAD_REQUEST,
                codigo,
                "Requisição inválida",
                detalhe.clone(),
                Vec::new(),
            ),
            Self::NaoAutenticado { codigo, detalhe } => (
                StatusCode::UNAUTHORIZED,
                codigo,
                "Não autenticado",
                detalhe.clone(),
                Vec::new(),
            ),
            Self::Proibido { detalhe } => (
                StatusCode::FORBIDDEN,
                "permissao-insuficiente",
                "Permissão insuficiente",
                detalhe.clone(),
                Vec::new(),
            ),
            Self::MidiaNaoSuportada { esperado } => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "midia-nao-suportada",
                "Content-Type não suportado",
                format!("envie o corpo com Content-Type: {esperado}"),
                Vec::new(),
            ),
            Self::RotaNaoEncontrada => (
                StatusCode::NOT_FOUND,
                "rota-nao-encontrada",
                "Rota não encontrada",
                "o caminho informado não existe".to_owned(),
                Vec::new(),
            ),
            Self::Indisponivel => (
                StatusCode::SERVICE_UNAVAILABLE,
                "servico-indisponivel",
                "Serviço indisponível",
                "uma dependência essencial não está disponível".to_owned(),
                Vec::new(),
            ),
            Self::Interno { detalhe } => {
                error!(erro = %detalhe, "erro interno");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "erro-interno",
                    "Erro interno",
                    "erro interno inesperado".to_owned(),
                    Vec::new(),
                )
            }
        }
    }
}

impl From<ErroDominio> for ApiError {
    fn from(erro: ErroDominio) -> Self {
        match erro {
            ErroDominio::Validacao(erros) => Self::Validacao(erros),
            ErroDominio::NaoEncontrado { recurso, id } => Self::NaoEncontrado { recurso, id },
            ErroDominio::Conflito(conflito) => Self::Conflito(conflito),
        }
    }
}

impl From<ErroServico> for ApiError {
    fn from(erro: ErroServico) -> Self {
        match erro {
            ErroServico::Dominio(dominio) => dominio.into(),
            ErroServico::Repositorio(erro) => Self::interno(erro),
            ErroServico::RequisicaoInvalida(detalhe) => Self::requisicao_invalida(detalhe),
            ErroServico::Interno(detalhe) => Self::interno(detalhe),
        }
    }
}

impl From<ErroValidacao> for ApiError {
    fn from(erro: ErroValidacao) -> Self {
        Self::Validacao(vec![erro])
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, codigo, title, detail, errors) = self.problema();
        let problema = ProblemDetails {
            tipo: format!("{BASE_PROBLEMA}/{codigo}"),
            title: title.to_owned(),
            status: status.as_u16(),
            detail,
            errors,
        };

        let mut resposta = (status, Json(problema)).into_response();
        resposta.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );

        resposta
    }
}

/// Corpo do Problem Details devolvido em qualquer erro.
#[derive(Debug, Serialize)]
struct ProblemDetails {
    #[serde(rename = "type")]
    tipo: String,
    title: String,
    status: u16,
    detail: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<CampoProblema>,
}

/// Erro de um campo específico no array `errors`.
#[derive(Debug, Serialize)]
struct CampoProblema {
    campo: String,
    mensagem: String,
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use biblioteca_core::erro::{Conflito, ErroDominio, Recurso};

    use super::ApiError;

    #[test]
    fn conflito_vira_409() {
        let resposta =
            ApiError::from(ErroDominio::conflito(Conflito::LivroIndisponivel)).into_response();

        assert_eq!(resposta.status(), StatusCode::CONFLICT);
        assert_eq!(
            resposta.headers()["content-type"],
            "application/problem+json"
        );
    }

    #[test]
    fn nao_encontrado_vira_404() {
        let resposta =
            ApiError::from(ErroDominio::nao_encontrado(Recurso::Autor, 3)).into_response();

        assert_eq!(resposta.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn validacao_vira_422() {
        let resposta =
            ApiError::from(ErroDominio::validacao("nome", "é obrigatório")).into_response();

        assert_eq!(resposta.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn nao_autenticado_vira_401_e_proibido_403() {
        assert_eq!(
            ApiError::nao_autenticado("token-invalido", "token inválido")
                .into_response()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            ApiError::proibido().into_response().status(),
            StatusCode::FORBIDDEN
        );
    }
}
