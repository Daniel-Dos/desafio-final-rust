CREATE TABLE usuarios (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    usuario TEXT NOT NULL CONSTRAINT usuarios_usuario_unico UNIQUE,
    senha_hash TEXT NOT NULL,
    papel TEXT NOT NULL CONSTRAINT usuarios_papel_valido
        CHECK (papel IN ('admin', 'bibliotecario', 'leitor')),
    criado_em TIMESTAMPTZ NOT NULL DEFAULT now()
);
