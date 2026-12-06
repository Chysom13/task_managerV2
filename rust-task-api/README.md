# Rust Task API (Backend)

Rust/Axum backend for TaskFlow. Provides JWT access-token auth with HttpOnly refresh-cookie rotation, task CRUD/stats endpoints, health/readiness probes, auth rate limiting, and refresh-token cleanup.

## Requirements

- Rust toolchain (stable; project uses Rust edition 2024)
- PostgreSQL
- SQLx CLI (for migrations)

## Setup

```bash
cd rust-task-api
cp .env.example .env   # Windows PowerShell: Copy-Item .env.example .env
```

Configure `.env` (at minimum `DATABASE_URL` and a strong `JWT_SECRET`).

Create databases (example):

```sql
CREATE DATABASE rust_task_manager;
CREATE DATABASE rust_task_manager_test;
```

Install SQLx CLI and run migrations:

```bash
cargo install sqlx-cli --no-default-features --features postgres
sqlx migrate run
```

Run the API:

```bash
cargo run
```

Default bind address: `http://127.0.0.1:3000` (`HOST=127.0.0.1`, `PORT=3000`).

## Environment configuration

See `.env.example` for the full list. Key variables:

- `HOST` (optional, default `127.0.0.1`): bind interface
- `PORT` (optional, default `3000`): bind port
- `DATABASE_URL` (required): PostgreSQL connection string
- `JWT_SECRET` (required): strong random secret (min 32 bytes decoded; weak patterns rejected)
- `JWT_ALGORITHM` (optional, default `HS256`; supported `HS256|HS384|HS512`)
- `ACCESS_TOKEN_EXPIRY_MINUTES` (default `15`)
- `REFRESH_TOKEN_EXPIRY_DAYS` (default `30`)
- `REFRESH_COOKIE_*` / `FRONTEND_ORIGINS` for cookie auth + CORS/origin checks
- `DB_MAX_CONNECTIONS` (default `5`), `DB_ACQUIRE_TIMEOUT_SECS` (default `5`)
- `REFRESH_TOKEN_CLEANUP_*` settings
- `TRUST_PROXY_HEADERS` + `AUTH_*_RATE_LIMIT_*` settings

Notes:
- `.env` is loaded via `dotenvy` at startup.
- Do not commit real secrets. `JWT_SECRET` is validated at startup.
- `HOST` defaults to `127.0.0.1` for local-only development. For containers/remote deployments, set `HOST=0.0.0.0` so the process is reachable from the container network/ingress, but keep it behind a trusted HTTPS reverse proxy (do not expose directly to the public internet).
- `PORT` defaults to `3000` and is validated as a TCP port (`1-65535`).
- `REFRESH_COOKIE_SECURE=true` is recommended for production; for local HTTP browser testing use `false`.

## Architecture (high level)

```text
HTTP request
  -> Axum router (routes/router.rs)
  -> middleware (CORS/trace/request-metrics/rate-limit/auth as applicable)
  -> domain handler (HTTP extraction/response mapping)
  -> domain service (validation/business rules/auth logic)
  -> domain repository (SQLx queries)
  -> PostgreSQL
```

### Module layout

- `src/config/` - env/config parsing (`auth.rs`) and DB pool setup (`database.rs`)
- `src/routes/` - router and health/readiness handlers
- `src/middleware/` - JWT auth middleware, active request tracking
- `src/domains/auth/` - auth handlers/service/repository/models + refresh-token cleanup
- `src/domains/tasks/` - task handlers/service/repository/models
- `src/shared/` - app state, API errors, extractors, rate limiter

### Shared state
`AppState` holds the DB pool, task/user repositories, auth config, rate limiter, and active-request counter (used for graceful shutdown drain).

## Database and migrations

Migrations are in `migrations/` and run with SQLx.

Main schema:
- `users` (email unique, username unique lowercase index, password hash)
- `tasks` (belongs to `users`, priority check constraint, `user_id` indexed / composite indexes)
- `refresh_tokens` (hashed token, family id, expiry/revocation/replacement metadata, indexes)

Apply migrations:

```bash
sqlx migrate run
```

Check status:

```bash
sqlx migrate info
```

The app also validates DB connectivity on startup (`SELECT 1`) and exposes `/ready` for readiness checks.

## Authentication & session model

- **Access token**: JWT bearer token (`Authorization: Bearer <token>`), short-lived (`ACCESS_TOKEN_EXPIRY_MINUTES`, default 15)
- **Refresh token**: opaque random token, stored server-side as SHA-256 hash only; sent to client as HttpOnly cookie
- **Rotation**: `/auth/refresh` rotates refresh tokens atomically (DB transaction) and issues a new access token + new refresh cookie
- **Reuse detection**: revoked/replaced/expired refresh token reuse revokes the token family (401)
- **Logout**: `/auth/logout` revokes the refresh-token family for the presented cookie (idempotent; clears cookie)
- **Logout all**: `/auth/logout-all` revokes all refresh tokens for the authenticated user

Security notes:
- Passwords are hashed with Argon2; password hashes are never returned.
- Raw refresh tokens are never stored in DB and never returned in JSON.
- Cookie-auth endpoints (`/auth/refresh`, `/auth/logout`, `/auth/logout-all`) require an allowed `Origin` header (`FRONTEND_ORIGINS`).
- CORS is configured with explicit allowed origins and credentials enabled.

## Rate limiting

Process-local, in-memory fixed-window limiter (not shared across instances).

- Applied to auth endpoints (`/auth/register`, `/auth/login`, `/auth/refresh`, `/auth/logout`, `/auth/logout-all`)
- General request limits by IP+scope; login additionally has per-account failure limiting
- Returns `429` with `Retry-After` and JSON message when exceeded
- Trusted proxy forwarding headers are used only when `TRUST_PROXY_HEADERS=true`

See `.env.example` for tunable limits/windows.

## Health, readiness, and shutdown

- `GET /health` - liveness (process is up)
- `GET /ready` - readiness (DB `SELECT 1` check; returns 503 when unavailable)

Graceful shutdown:
- listens for `Ctrl+C` and (on Unix) `SIGTERM`
- stops accepting new connections after shutdown signal
- waits for in-flight requests to drain (30s timeout) before exit
- also stops refresh-token cleanup task during shutdown

## API reference

See [`docs/API.md`](docs/API.md) for endpoint-level request/response details.

## Tests and checks

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Integration tests cover auth flows, refresh rotation/reuse detection, cookies/origin checks, rate limiting, cleanup behavior, and task regressions (see `tests/`).

## Production deployment

See [`docs/PRODUCTION_DEPLOYMENT.md`](docs/PRODUCTION_DEPLOYMENT.md) for the production environment checklist, reverse-proxy/TLS expectations, migration/backup runbook, and verification checklist.

## Operational notes / limitations

- Rate limiter and some counters are process-local (single-instance assumption).
- Readiness currently checks DB connectivity only.
- Access-token revocation before expiry is not implemented (refresh-token revocation/logout-all and secret rotation semantics still apply).
