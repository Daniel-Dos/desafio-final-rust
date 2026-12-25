//! Paginação comum às listagens.

use crate::error::ApiError;
use crate::service::Paginacao;
use serde::Deserialize;

/// Query string de paginação (`limite` e `offset`).
#[derive(Debug, Deserialize)]
pub struct PaginacaoQuery {
    /// Quantidade máxima de itens (1 a 100).
    pub limite: Option<i64>,
    /// Quantidade de itens ignorada.
    pub offset: Option<i64>,
}

impl PaginacaoQuery {
    /// Valida e converte a query em paginação de serviço.
    pub fn paginacao(&self) -> Result<Paginacao, ApiError> {
        let limite = self.limite.unwrap_or(Paginacao::LIMITE_PADRAO);
        let offset = self.offset.unwrap_or(0);

        if !(1..=Paginacao::LIMITE_MAXIMO).contains(&limite) {
            return Err(ApiError::requisicao_invalida(format!(
                "limite deve estar entre 1 e {}",
                Paginacao::LIMITE_MAXIMO
            )));
        }

        if offset < 0 {
            return Err(ApiError::requisicao_invalida(
                "offset não pode ser negativo",
            ));
        }

        Ok(Paginacao { limite, offset })
    }
}

#[cfg(test)]
mod tests {
    use super::PaginacaoQuery;

    #[test]
    fn aplica_padroes() {
        let paginacao = PaginacaoQuery {
            limite: None,
            offset: None,
        }
        .paginacao()
        .expect("padrões válidos");

        assert_eq!(paginacao.limite, 20);
        assert_eq!(paginacao.offset, 0);
    }

    #[test]
    fn rejeita_limite_fora_da_faixa() {
        let erro = PaginacaoQuery {
            limite: Some(0),
            offset: None,
        }
        .paginacao();

        assert!(erro.is_err());
    }

    #[test]
    fn rejeita_offset_negativo() {
        let erro = PaginacaoQuery {
            limite: None,
            offset: Some(-1),
        }
        .paginacao();

        assert!(erro.is_err());
    }
}
