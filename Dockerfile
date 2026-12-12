# syntax=docker/dockerfile:1

# ---- build ----------------------------------------------------------------
FROM rust:1.100-slim-bookworm AS builder

WORKDIR /app

# `libsqlite3-sys` compila o SQLite embutido; precisa de compilador C.
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential pkg-config \
    && rm -rf /var/lib/apt/lists/*

# Copie primeiro os manifests para aproveitar o cache de camadas.
COPY Cargo.toml Cargo.lock ./
COPY crates/biblioteca-core/Cargo.toml crates/biblioteca-core/Cargo.toml
COPY crates/biblioteca-api/Cargo.toml crates/biblioteca-api/Cargo.toml

# Código e migrations de fato.
COPY crates ./crates

RUN cargo build --release --locked -p biblioteca-api

# ---- runtime --------------------------------------------------------------
FROM debian:bookworm-slim AS biblioteca-api

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 10001 app \
    && mkdir -p /data \
    && chown app:app /data

COPY --from=builder /app/target/release/biblioteca-api /usr/local/bin/biblioteca-api

ENV APP_ADDR=0.0.0.0:8080 \
    DATABASE_URL=sqlite:///data/biblioteca.db \
    RUST_LOG=info \
    APP_ENV=production

EXPOSE 8080
USER app
WORKDIR /app

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/health/live || exit 1

CMD ["biblioteca-api"]
