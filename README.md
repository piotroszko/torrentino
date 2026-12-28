# Torrentino

Rust API and SolidJS frontend workspace. This repository starts with a health endpoint and a generated TypeScript SDK pipeline; product-specific domain behavior is intentionally not assumed.

## Stack

- Backend: Rust 2024, Axum, utoipa / utoipa-axum OpenAPI
- Frontend: SolidJS, Vite, Tailwind CSS v4, Bun
- API client: `@hey-api/openapi-ts` generated from the Rust API contract
- Backend foundations: reusable job workers, structured logging, SQLite connection setup, global runtime config, an in-memory cache, and a migration runner

## Requirements

- Rust toolchain with edition 2024 support
- Bun
- GNU Make

## Quick start

```sh
make setup
make dev
```

- UI: http://127.0.0.1:5173
- API health: http://127.0.0.1:8787/api/v1/health
- OpenAPI JSON: http://127.0.0.1:8787/api/openapi.json

`make setup` installs frontend dependencies and generates the API client. Run `make dev-backend` or `make dev-frontend` to start either side separately. The frontend proxies `/api` requests to the backend.

## Generate the TypeScript SDK

```sh
make api-generate
```

This exports the OpenAPI contract directly from the Rust server crate and generates bindings in `frontend/src/api/generated/http/`. Generated files and the intermediate `frontend/openapi.json` are ignored by git. Regenerate after changing API routes or schemas.

The API uses `DATABASE_URL` when set; otherwise it creates `backend/data/torrentino.db` with SQLite. The migration crate is wired into startup and ready for project-specific migrations. Shared worker primitives are in `backend/crates/jobs`; the logger, SQLite connection helper, and repository checker live in `backend/crates/logger`, `backend/crates/storage`, and `backend/tools/repo-check`.

The logger crate is adapted from PoliRoute's `poliroute-logger` crate and remains licensed under GPL-3.0-only. See its `README.md` for provenance and `backend/crates/logger/LICENSE` for the license text.

## Runtime configuration and cache

`backend/crates/config` provides typed, database-backed global settings; `backend/crates/cache` provides the in-memory `QuickCache` backend and cache-aside helpers. Startup seeds `app.name` and `server.bind_addr` in SQLite. `BIND_ADDR` overrides the stored bind address. The health endpoint reads the cached app name. Add settings to `DEFAULT_DEFINITIONS` in the config crate; supported types are boolean, integer, float, and string. `ConfigService::set` persists a value and invalidates its cache entry.

Configuration values are stored as plaintext in SQLite. Do not put credentials or other secrets in this store. Scoped config overrides and extension-specific settings were intentionally left out.

## Checks

```sh
make check
```
