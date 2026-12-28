# Workspace guidance

- `backend/` is the Rust 2024 workspace; `frontend/` is SolidJS + Vite + Tailwind v4 managed by Bun.
- `make setup` installs frontend dependencies. `make dev` starts the API and frontend; individual targets are `make dev-backend` and `make dev-frontend`.
- API contracts are defined in Rust with utoipa. Run `make api-generate` after changing endpoint schemas or routes. Do not edit `frontend/src/api/generated/` by hand.
- Global typed config definitions live in `backend/crates/config`; runtime config values are plaintext, so never store secrets there. Cache helpers live in `backend/crates/cache`.
- Reusable Solid components live in `frontend/src/ui` and export through `frontend/src/ui/index.ts`; keep new components accessible and theme-token based.
- Run `make check` after changes; backend checks use `cargo repo-check` and `cargo test --workspace`.
- Runtime SQLite files and logs belong under `backend/data/` and `backend/logs/`; do not commit them.
- Production deployment uses the root `Dockerfile` and `docker-compose.yml`; keep the Coolify FQDN service variable and `/data` volume aligned with the server’s runtime paths.
