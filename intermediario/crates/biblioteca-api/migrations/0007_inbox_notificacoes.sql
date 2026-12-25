CREATE TABLE inbox_evento (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    evento_id TEXT NOT NULL CONSTRAINT inbox_evento_evento_unico UNIQUE,
    tipo TEXT NOT NULL,
    processado_em TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE notificacoes (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    evento_id TEXT NOT NULL CONSTRAINT notificacoes_evento_unico UNIQUE,
    emprestimo_id BIGINT NOT NULL,
    tipo TEXT NOT NULL,
    leitor TEXT NOT NULL,
    mensagem TEXT NOT NULL,
    criado_em TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_notificacoes_emprestimo ON notificacoes (emprestimo_id);
