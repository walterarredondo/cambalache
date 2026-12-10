# syntax=docker/dockerfile:1.7
#
# Imágenes de Cambalache (`SRV-DEPLOY-001`). Contexto de compilación: raíz del repositorio.
#   docker build -f deploy/Dockerfile --target server   -t cambalache-server:v1   .
#   docker build -f deploy/Dockerfile --target ahb-node -t cambalache-ahb-node:v1 .
# Normalmente no hace falta: `deploy/cambalache.sh` lo hace por ti.

# ── 1. Interfaz web (apps/web) ──────────────────────────────────────────────
FROM node:22-alpine AS web
WORKDIR /src
# El conector de billeteras aún vive como PoC en lab/ (ver atlas/wallet/inbox.md).
COPY lab/wallet/tangem-connector/package.json lab/wallet/tangem-connector/package.json
COPY lab/wallet/tangem-connector/src lab/wallet/tangem-connector/src
COPY apps/web/package.json apps/web/package-lock.json apps/web/
COPY apps/web/scripts apps/web/scripts
RUN --mount=type=cache,target=/root/.npm cd apps/web && npm ci --no-audit --no-fund
COPY apps/web apps/web
RUN cd apps/web && npm run build

# ── 2. Binarios Rust (servidor y nodo temporal) ─────────────────────────────
FROM rust:1-alpine AS rust
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked --bin cambalache-server --bin cambalache-ahb-node \
    && mkdir -p /out \
    && cp target/release/cambalache-server target/release/cambalache-ahb-node /out/ \
    && strip /out/*

# ── 3a. Nodo temporal: imagen mínima, sin estado en disco ───────────────────
FROM alpine:3.22 AS ahb-node
RUN addgroup -S ahb && adduser -S -D -H -G ahb ahb
COPY --from=rust /out/cambalache-ahb-node /usr/local/bin/cambalache-ahb-node
USER ahb
EXPOSE 9100
ENV BIND_ADDR=0.0.0.0:9100 RUST_LOG=info
ENTRYPOINT ["/usr/local/bin/cambalache-ahb-node"]

# ── 3b. Servidor + interfaz web (imagen por defecto) ────────────────────────
FROM alpine:3.22 AS server
RUN apk add --no-cache ca-certificates wget \
    && addgroup -S cambalache && adduser -S -D -H -G cambalache cambalache \
    && mkdir -p /data /app/ui && chown -R cambalache:cambalache /data /app
COPY --from=rust /out/cambalache-server /usr/local/bin/cambalache-server
COPY --from=web /src/apps/web/dist /app/ui
USER cambalache
WORKDIR /app
EXPOSE 8080
VOLUME ["/data"]
ENV BIND_ADDR=0.0.0.0:8080 \
    DATABASE_URL=sqlite:///data/cambalache.db?mode=rwc \
    RETENTION_MODE=ephemeral \
    STATIC_UI_DIR=/app/ui \
    RUST_LOG=info
HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD wget -qO- http://127.0.0.1:8080/api/v1/health >/dev/null 2>&1 || exit 1
ENTRYPOINT ["/usr/local/bin/cambalache-server"]
