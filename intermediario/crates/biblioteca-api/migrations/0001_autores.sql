CREATE TABLE autores (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    nome TEXT NOT NULL CONSTRAINT autores_nome_nao_vazio
        CHECK (char_length(btrim(nome)) > 0)
);
