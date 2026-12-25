//! Testes de integração do recurso de autores.

mod common;

use axum::http::{StatusCode, header};
use serde_json::json;

use common::{AppTeste, criar_autor, criar_livro, delete, get, post_bruto, post_json};

#[tokio::test]
async fn cria_autor_e_devolve_location() {
    let app = AppTeste::nova().await;

    let resposta = post_json(&app, "/autores", json!({ "nome": "Machado de Assis" })).await;

    assert_eq!(resposta.status, StatusCode::CREATED);
    assert_eq!(
        resposta
            .headers
            .get(header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/autores/1")
    );
    assert_eq!(resposta.content_type(), "application/json");
    let corpo = resposta.json();
    assert_eq!(corpo["id"], 1);
    assert_eq!(corpo["nome"], "Machado de Assis");
}

#[tokio::test]
async fn normaliza_nome_removendo_espacos() {
    let app = AppTeste::nova().await;

    let resposta = post_json(&app, "/autores", json!({ "nome": "  Clarice Lispector  " })).await;

    assert_eq!(resposta.status, StatusCode::CREATED);
    assert_eq!(resposta.json()["nome"], "Clarice Lispector");
}

#[tokio::test]
async fn busca_autor_existente() {
    let app = AppTeste::nova().await;
    let id = criar_autor(&app, "Machado de Assis").await;

    let resposta = get(&app, &format!("/autores/{id}")).await;

    assert_eq!(resposta.status, StatusCode::OK);
    assert_eq!(resposta.json()["id"], id);
}

#[tokio::test]
async fn busca_autor_inexistente_devolve_404() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/autores/999").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
    assert_eq!(resposta.content_type(), "application/problem+json");
    let corpo = resposta.json();
    assert_eq!(corpo["status"], 404);
    assert_eq!(corpo["detail"], "autor 999 não encontrado");
}

#[tokio::test]
async fn lista_autores_com_paginacao() {
    let app = AppTeste::nova().await;
    for nome in ["Ana", "Bruno", "Carla"] {
        criar_autor(&app, nome).await;
    }

    let todos = get(&app, "/autores").await;
    assert_eq!(todos.status, StatusCode::OK);
    assert_eq!(todos.json().as_array().map(Vec::len), Some(3));

    let pagina = get(&app, "/autores?limite=2&offset=1").await;
    let corpo = pagina.json();
    assert_eq!(corpo.as_array().map(Vec::len), Some(2));
    assert_eq!(corpo[0]["nome"], "Bruno");
}

#[tokio::test]
async fn rejeita_nome_vazio_com_problem_details() {
    let app = AppTeste::nova().await;

    let resposta = post_json(&app, "/autores", json!({ "nome": "   " })).await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resposta.content_type(), "application/problem+json");
    let corpo = resposta.json();
    assert_eq!(corpo["title"], "Dados inválidos");
    assert_eq!(corpo["errors"][0]["campo"], "nome");
    assert_eq!(corpo["errors"][0]["mensagem"], "é obrigatório");
}

#[tokio::test]
async fn rejeita_query_invalida_com_400() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/autores?limite=0").await;

    assert_eq!(resposta.status, StatusCode::BAD_REQUEST);
    assert_eq!(resposta.content_type(), "application/problem+json");
}

#[tokio::test]
async fn rejeita_json_malformado_com_400() {
    let app = AppTeste::nova().await;

    let resposta = post_bruto(&app, "/autores", Some("application/json"), "{ invalido").await;

    assert_eq!(resposta.status, StatusCode::BAD_REQUEST);
    assert_eq!(resposta.content_type(), "application/problem+json");
}

#[tokio::test]
async fn rejeita_content_type_ausente_com_415() {
    let app = AppTeste::nova().await;

    let resposta = post_bruto(&app, "/autores", None, r#"{"nome":"Ana"}"#).await;

    assert_eq!(resposta.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(resposta.content_type(), "application/problem+json");
}

#[tokio::test]
async fn rota_inexistente_devolve_404_com_problem_details() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/nao-existe").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
    assert_eq!(resposta.content_type(), "application/problem+json");
}

#[tokio::test]
async fn remove_autor_sem_livros() {
    let app = AppTeste::nova().await;
    let id = criar_autor(&app, "Machado de Assis").await;

    let remocao = delete(&app, &format!("/autores/{id}")).await;
    assert_eq!(remocao.status, StatusCode::NO_CONTENT);
    assert!(remocao.texto.is_empty());

    let busca = get(&app, &format!("/autores/{id}")).await;
    assert_eq!(busca.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn remove_autor_inexistente_devolve_404() {
    let app = AppTeste::nova().await;

    let resposta = delete(&app, "/autores/42").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn remove_autor_com_livros_devolve_409() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;

    let resposta = delete(&app, &format!("/autores/{autor}")).await;

    assert_eq!(resposta.status, StatusCode::CONFLICT);
    let corpo = resposta.json();
    assert_eq!(
        corpo["type"],
        "https://lets-rust.dev/problemas/autor-com-livros"
    );
}
