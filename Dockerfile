# syntax=docker/dockerfile:1

FROM rust:1.99-bookworm AS backend-build
WORKDIR /workspace/backend
COPY backend/ ./
RUN cargo build --release --locked -p torrentino-server --bin torrentino \
    && ./target/release/torrentino --openapi > /tmp/openapi.json

FROM oven/bun:1.4.5 AS frontend-build
WORKDIR /app
COPY frontend/package.json frontend/bun.lock ./
RUN bun install --frozen-lockfile
COPY frontend/ ./
COPY --from=backend-build /tmp/openapi.json /app/openapi.json
RUN OPENAPI_INPUT=/app/openapi.json OPENAPI_OUTPUT=src/api/generated/http ./node_modules/.bin/openapi-ts
RUN bun run build

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl libsqlite3-0 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 torrentino \
    && useradd --system --uid 10001 --gid torrentino --home-dir /data --shell /usr/sbin/nologin torrentino \
    && mkdir -p /data /app/static \
    && chown -R torrentino:torrentino /data

COPY --from=backend-build /workspace/backend/target/release/torrentino /usr/local/bin/torrentino
COPY --from=frontend-build /app/dist /app/static

ENV BIND_ADDR=0.0.0.0:8787 \
    DATABASE_URL=sqlite:///data/torrentino.db?mode=rwc \
    STATIC_DIR=/app/static

WORKDIR /data
USER torrentino
EXPOSE 8787
VOLUME ["/data"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8787/api/v1/health || exit 1

ENTRYPOINT ["/usr/local/bin/torrentino"]
