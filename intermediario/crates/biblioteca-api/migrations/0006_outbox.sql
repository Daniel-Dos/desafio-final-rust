CREATE TABLE outbox_evento (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    agregado_tipo TEXT NOT NULL,
    agregado_id BIGINT NOT NULL,
    tipo TEXT NOT NULL,
    payload JSONB NOT NULL,
    correlation_id TEXT NOT NULL,
    criado_em TIMESTAMPTZ NOT NULL DEFAULT now(),
    publicado_em TIMESTAMPTZ,
    tentativas INTEGER NOT NULL DEFAULT 0,
    proxima_tentativa_em TIMESTAMPTZ NOT NULL DEFAULT now(),
    ultimo_erro TEXT
);

-- Relay busca apenas eventos pendentes prontos para publicar.
CREATE INDEX idx_outbox_pendentes
    ON outbox_evento (proxima_tentativa_em, id)
    WHERE publicado_em IS NULL;

CREATE INDEX idx_outbox_agregado
    ON outbox_evento (agregado_tipo, agregado_id);
