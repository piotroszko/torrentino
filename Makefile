.PHONY: setup dev dev-backend dev-frontend api-generate check

setup:
	cd frontend && bun install --frozen-lockfile
	$(MAKE) api-generate

# Run this target to start both processes; use Ctrl-C to stop the make job.
dev:
	$(MAKE) -j2 dev-backend dev-frontend

dev-backend:
	cd backend && cargo run -p torrentino-server

dev-frontend:
	cd frontend && bun run dev

api-generate:
	cd frontend && bun run api:generate

check:
	cd backend && cargo repo-check && cargo test --workspace
	$(MAKE) api-generate
	cd frontend && bun run format:check && bun run lint && bun run typecheck && bun run build
