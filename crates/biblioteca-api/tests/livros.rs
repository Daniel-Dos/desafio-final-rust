//! Testes de integração do recurso de livros.

mod common;

use axum::http::StatusCode;
use serde_json::json;

use common::{
    AppTeste, criar_autor, criar_emprestimo, criar_livro, delete, get, post_json, put_json,
};

#[tokio::test]
async fn cria_livro_e_devolve_location() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;

    let resposta = post_json(
        &app,
        "/livros",
        json!({
            "titulo": "Dom Casmurro",
            "isbn": "978-85-359-1066-3",
            "ano": 1899,
            "autorId": autor,
        }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::CREATED);
    assert_eq!(
        resposta
            .headers
            .get(axum::http::header::LOCATION)
            .and_then(|v| v.to_str().ok()),
        Some("/livros/1")
    );
    let corpo = resposta.json();
    assert_eq!(corpo["titulo"], "Dom Casmurro");
    assert_eq!(corpo["isbn"], "9788535910663");
    assert_eq!(corpo["disponivel"], true);
    assert_eq!(corpo["autorId"], autor);
}

#[tokio::test]
async fn busca_livro_inexistente_devolve_404() {
    let app = AppTeste::nova().await;

    let resposta = get(&app, "/livros/404").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
    assert_eq!(resposta.json()["detail"], "livro 404 não encontrado");
}

#[tokio::test]
async fn rejeita_livro_invalido_listando_todos_os_campos() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;

    let resposta = post_json(
        &app,
        "/livros",
        json!({ "titulo": " ", "isbn": "abc", "ano": 1400, "autorId": autor }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    let corpo = resposta.json();
    let campos: Vec<&str> = corpo["errors"]
        .as_array()
        .expect("array de erros")
        .iter()
        .map(|erro| erro["campo"].as_str().expect("campo"))
        .collect();
    assert_eq!(campos, ["titulo", "isbn", "ano"]);
}

#[tokio::test]
async fn rejeita_autor_inexistente_com_422() {
    let app = AppTeste::nova().await;

    let resposta = post_json(
        &app,
        "/livros",
        json!({ "titulo": "Livro", "isbn": "1234567890", "ano": 2000, "autorId": 99 }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resposta.json()["errors"][0]["campo"], "autorId");
}

#[tokio::test]
async fn rejeita_isbn_duplicado_com_409() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;

    let resposta = post_json(
        &app,
        "/livros",
        json!({ "titulo": "Outro", "isbn": "9788535910663", "ano": 1900, "autorId": autor }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::CONFLICT);
    assert_eq!(
        resposta.json()["type"],
        "https://lets-rust.dev/problemas/isbn-duplicado"
    );
}

#[tokio::test]
async fn lista_livros_com_filtros() {
    let app = AppTeste::nova().await;
    let machado = criar_autor(&app, "Machado de Assis").await;
    let clarice = criar_autor(&app, "Clarice Lispector").await;
    let dom = criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, machado).await;
    criar_livro(&app, "A Hora da Estrela", "9788520932959", 1977, clarice).await;
    criar_emprestimo(&app, dom, "Ana", 10).await;

    let por_autor = get(&app, &format!("/livros?autorId={clarice}")).await;
    assert_eq!(por_autor.status, StatusCode::OK);
    assert_eq!(por_autor.json().as_array().map(Vec::len), Some(1));

    let disponiveis = get(&app, "/livros?disponivel=true").await;
    let corpo = disponiveis.json();
    assert_eq!(corpo.as_array().map(Vec::len), Some(1));
    assert_eq!(corpo[0]["titulo"], "A Hora da Estrela");

    let indisponiveis = get(&app, "/livros?disponivel=false").await;
    assert_eq!(indisponiveis.json().as_array().map(Vec::len), Some(1));

    let busca = get(&app, "/livros?q=casmurro").await;
    assert_eq!(busca.json().as_array().map(Vec::len), Some(1));

    let busca_isbn = get(&app, "/livros?q=9788520932959").await;
    assert_eq!(busca_isbn.json().as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn atualiza_livro() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    let id = criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;

    let resposta = put_json(
        &app,
        &format!("/livros/{id}"),
        json!({ "titulo": "Dom Casmurro (edição revisada)", "isbn": "9788535910664", "ano": 1900, "autorId": autor }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::OK);
    let corpo = resposta.json();
    assert_eq!(corpo["titulo"], "Dom Casmurro (edição revisada)");
    assert_eq!(corpo["isbn"], "9788535910664");
}

#[tokio::test]
async fn atualiza_para_autor_inexistente_devolve_422() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    let livro = criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;

    let resposta = put_json(
        &app,
        &format!("/livros/{livro}"),
        json!({ "titulo": "Dom Casmurro", "isbn": "9788535910663", "ano": 1899, "autorId": 99 }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(resposta.json()["errors"][0]["campo"], "autorId");
}

#[tokio::test]
async fn atualiza_livro_inexistente_devolve_404() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;

    let resposta = put_json(
        &app,
        "/livros/50",
        json!({ "titulo": "Livro", "isbn": "1234567890", "ano": 2000, "autorId": autor }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn atualiza_para_isbn_de_outro_livro_devolve_409() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;
    let outro = criar_livro(&app, "Memórias Póstumas", "9788535910664", 1881, autor).await;

    let resposta = put_json(
        &app,
        &format!("/livros/{outro}"),
        json!({ "titulo": "Memórias Póstumas", "isbn": "9788535910663", "ano": 1881, "autorId": autor }),
    )
    .await;

    assert_eq!(resposta.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn remove_livro_sem_emprestimos() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    let id = criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;

    let remocao = delete(&app, &format!("/livros/{id}")).await;
    assert_eq!(remocao.status, StatusCode::NO_CONTENT);

    let busca = get(&app, &format!("/livros/{id}")).await;
    assert_eq!(busca.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn remove_livro_com_emprestimo_devolve_409() {
    let app = AppTeste::nova().await;
    let autor = criar_autor(&app, "Machado de Assis").await;
    let livro = criar_livro(&app, "Dom Casmurro", "9788535910663", 1899, autor).await;
    let emprestimo = criar_emprestimo(&app, livro, "Ana", 10).await;
    assert_eq!(emprestimo.status, StatusCode::CREATED);

    let resposta = delete(&app, &format!("/livros/{livro}")).await;

    assert_eq!(resposta.status, StatusCode::CONFLICT);
    assert_eq!(
        resposta.json()["type"],
        "https://lets-rust.dev/problemas/livro-com-emprestimos"
    );
}

#[tokio::test]
async fn remove_livro_inexistente_devolve_404() {
    let app = AppTeste::nova().await;

    let resposta = delete(&app, "/livros/77").await;

    assert_eq!(resposta.status, StatusCode::NOT_FOUND);
}
