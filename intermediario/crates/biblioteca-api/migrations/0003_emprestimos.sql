CREATE TABLE emprestimos (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    livro_id BIGINT NOT NULL CONSTRAINT emprestimos_livro_fk
        REFERENCES livros (id) ON DELETE RESTRICT,
    leitor TEXT NOT NULL CONSTRAINT emprestimos_leitor_nao_vazio
        CHECK (char_length(btrim(leitor)) > 0),
    emprestado_em TIMESTAMPTZ NOT NULL,
    devolucao_prevista TIMESTAMPTZ NOT NULL,
    devolvido_em TIMESTAMPTZ,
    CONSTRAINT emprestimos_prazo_valido CHECK (devolucao_prevista > emprestado_em)
);

-- Um único empréstimo ativo por livro, garantido pelo banco.
CREATE UNIQUE INDEX idx_emprestimo_ativo
    ON emprestimos (livro_id)
    WHERE devolvido_em IS NULL;

-- Filtros de listagem e paginação por situação.
CREATE INDEX idx_emprestimos_livro_id ON emprestimos (livro_id, id);
CREATE INDEX idx_emprestimos_ativos ON emprestimos (id) WHERE devolvido_em IS NULL;
CREATE INDEX idx_emprestimos_devolvidos ON emprestimos (id) WHERE devolvido_em IS NOT NULL;
