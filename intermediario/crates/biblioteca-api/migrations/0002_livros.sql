CREATE TABLE livros (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    titulo TEXT NOT NULL CONSTRAINT livros_titulo_nao_vazio
        CHECK (char_length(btrim(titulo)) > 0),
    isbn TEXT NOT NULL CONSTRAINT livros_isbn_unico UNIQUE,
    ano INTEGER NOT NULL CONSTRAINT livros_ano_valido
        CHECK (ano BETWEEN 1500 AND 9999),
    autor_id BIGINT NOT NULL CONSTRAINT livros_autor_fk
        REFERENCES autores (id) ON DELETE RESTRICT
);

-- Filtro por autor com ordenação por id e paginação.
CREATE INDEX idx_livros_autor_id ON livros (autor_id, id);
-- Filtro por ano e ordenação estável.
CREATE INDEX idx_livros_ano_id ON livros (ano, id);
-- Busca por prefixo de título em minúsculas (usada quando o termo não começa com curinga).
CREATE INDEX idx_livros_titulo_lower ON livros (lower(titulo) text_pattern_ops);
