CREATE TABLE livros (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    titulo TEXT NOT NULL,
    isbn TEXT NOT NULL UNIQUE,
    ano INTEGER NOT NULL,
    autor_id INTEGER NOT NULL REFERENCES autores (id) ON DELETE RESTRICT
);

CREATE INDEX idx_livros_autor ON livros (autor_id);
