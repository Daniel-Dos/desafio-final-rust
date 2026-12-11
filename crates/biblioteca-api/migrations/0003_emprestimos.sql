CREATE TABLE emprestimos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    livro_id INTEGER NOT NULL REFERENCES livros (id) ON DELETE RESTRICT,
    leitor TEXT NOT NULL,
    emprestado_em TEXT NOT NULL,
    devolucao_prevista TEXT NOT NULL,
    devolvido_em TEXT
);

CREATE INDEX idx_emprestimos_livro ON emprestimos (livro_id);

CREATE UNIQUE INDEX idx_emprestimo_ativo
    ON emprestimos (livro_id)
    WHERE devolvido_em IS NULL;
