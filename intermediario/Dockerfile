# syntax=docker/dockerfile:1.7
FROM rust:1.100-slim-bookworm AS builder
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates

# Build de release com LTO thin e 1 codegen unit definidos no perfil do workspace.
RUN cargo build --locked --release -p biblioteca-api \
    && cp target/release/biblioteca-api /usr/local/bin/biblioteca-api

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home biblioteca

COPY --from=builder /usr/local/bin/biblioteca-api /usr/local/bin/biblioteca-api

USER biblioteca
ENV APP_ADDR=0.0.0.0:8080
EXPOSE 8080

HEALTHCHECK --interval=10s --timeout=3s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/health/live || exit 1

ENTRYPOINT ["/usr/local/bin/biblioteca-api"]
