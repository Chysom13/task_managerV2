# Production Deployment Runbook (TaskFlow / rust-task-api)

This document is an operator runbook for a **safe initial production deployment** of the existing Rust/Axum backend and the Vite/React frontend. It is **not** provider-specific and does **not** claim the application is fully production-ready. It distinguishes application behavior from reverse-proxy/hosting/database responsibilities.

**Scope:** single-instance initial deployment. Do not scale to multiple backend instances until process-local limitations are addressed (see Known limitations).

## 1. Deployment architecture (recommended initial)

Recommended same-site topology (same registrable domain):

- Frontend (static): `https://app.example.com` (CDN/static hosting)
- Backend API: `https://api.example.com` (behind HTTPS reverse proxy/ingress)
- Database: managed PostgreSQL on private network (TLS enabled)
- Reverse proxy/ingress: TLS termination, HTTP->HTTPS redirect, forwarding header sanitization, request limits/timeouts

```mermaid
flowchart TB
  Browser[Browser] -->|HTTPS app.example.com| CDN[Static Hosting/CDN\nVite dist assets]
  Browser -->|HTTPS api.example.com\nJSON + Bearer access token\nrefresh cookie /auth/*| Edge[Trusted Reverse Proxy / Ingress\nTLS, HSTS, security headers, limits]
  Edge -->|private network| API[Rust Axum API (single instance)\nHOST/PORT configured]
  API -->|TLS/private network| DB[(Managed PostgreSQL)]
  Ops[CI/Operator] -->|sqlx migrate run (controlled step)| DB
  Ops -->|deploy static assets| CDN
  Ops -->|deploy backend release| API
```

**Why single-instance initially:** auth rate limiting and refresh-token cleanup scheduling are process-local in-memory state. Multi-instance deployment requires shared coordination/infrastructure (out of scope).

## 2. Environment configuration checklist

Use placeholders only. Store secrets in a secret manager / platform secret store. Do not commit real `.env` files.

### Backend (required/important)

| Variable | Local dev (typical) | Production recommendation | Notes |
|---|---|---|---|
| `HOST` | `127.0.0.1` | `0.0.0.0` (inside container/private network) **only behind trusted proxy** | Binds listen interface. Do not expose directly to public internet. |
| `PORT` | `3000` | Platform-assigned or fixed internal port (e.g. `3000`) | Must match proxy upstream config. |
| `DATABASE_URL` | local Postgres URL | managed Postgres URL with TLS/private endpoint | Secret. Least-privilege DB user. |
| `JWT_SECRET` | strong random local secret | strong random secret (>= 32 bytes material) from secret manager | Secret. Rotation invalidates active access tokens; plan rotation window. |
| `JWT_ALGORITHM` | `HS256` | `HS256` (or supported HS384/HS512) | Must match token validation/signing. |
| `ACCESS_TOKEN_EXPIRY_MINUTES` | `15` | `15` (or short-lived per policy) | Short-lived access tokens. |
| `REFRESH_TOKEN_EXPIRY_DAYS` | `30` | `30` (review per policy) | Affects refresh cookie max-age. |
| `REFRESH_COOKIE_NAME` | `refresh_token` | keep default unless needed | HttpOnly cookie name. |
| `REFRESH_COOKIE_SECURE` | `false` for HTTP local dev only | `true` | Required with HTTPS and for `SameSite=None`. |
| `REFRESH_COOKIE_PATH` | `/auth` | `/auth` | Limits cookie scope. |
| `REFRESH_COOKIE_SAMESITE` | `Lax` | `Lax` for same-site subdomain deployment | `None` requires `Secure=true` and CSRF review. |
| `FRONTEND_ORIGINS` | `http://localhost:5173,http://127.0.0.1:5173` | `https://app.example.com` (exact origin(s) only) | No wildcards. Used for CORS allowlist and cookie-auth Origin checks. |
| `TRUST_PROXY_HEADERS` | `false` | `true` **only** when behind a trusted proxy that sanitizes/overwrites forwarding headers and blocks direct access | If enabled without a trusted proxy, clients can spoof forwarded IPs. Current app assumes a single trusted proxy hop (uses rightmost sanitized XFF IP); multi-hop chains require edge normalization or keep false. |
| `DB_MAX_CONNECTIONS` | `5` | size per instance; total across instances < DB limit | Also consider migration/admin connections. |
| `DB_ACQUIRE_TIMEOUT_SECS` | `5` | `5` (tune with load tests) | Fail fast when pool exhausted. |
| `REFRESH_TOKEN_CLEANUP_*` | defaults | keep enabled; review interval/retention/batch | Retention must be >= refresh token expiry days (enforced). |
| `AUTH_*_RATE_LIMIT_*` | defaults | keep defaults or tune conservatively | Process-local only (single instance). |

### Frontend

| Variable | Local dev | Production |
|---|---|---|
| `VITE_API_URL` | `http://127.0.0.1:3000` | `https://api.example.com` |

`VITE_*` values are embedded at build time. Build a separate artifact per environment (do not reuse a dev-built bundle for production).

## 3. HTTPS and reverse proxy

The Rust app serves plain HTTP and does **not** terminate TLS.

Configure the trusted reverse proxy/ingress to:

- Terminate TLS with valid certificates for `app.example.com` and `api.example.com`.
- Redirect HTTP to HTTPS.
- Set HSTS at the HTTPS edge (e.g. `Strict-Transport-Security`) after confirming HTTPS readiness.
- Forward requests to backend private address/port (`HOST`/`PORT`).
- Overwrite/sanitize `X-Forwarded-For` / `X-Real-IP` (or equivalent) and do not pass untrusted client-supplied forwarding headers through.
- Block direct public access to the backend origin; only proxy may reach it.
- Enforce request size and timeout limits (recommended; see below).
- Optionally add/standardize security headers at edge for frontend and API responses.

### Security headers

Backend currently sets safe API defaults (application-level): `X-Content-Type-Options: nosniff`, `Referrer-Policy: strict-origin-when-cross-origin`, `X-Frame-Options: DENY`, `Permissions-Policy: camera=(), microphone=(), geolocation=()`.

Configure at reverse proxy/CDN (especially for frontend HTML/assets): HSTS, CSP, and any additional policies needed by the frontend. Do **not** assume backend API CSP is suitable for the SPA. A frontend CSP must be tested carefully (scripts/styles/assets/connect-src for `https://api.example.com`).

### Proxy limits/timeouts (recommended)

The backend now enforces a conservative request body limit (64 KiB) for API requests. Still configure proxy limits:

- Max request body size (at least allow normal JSON API payloads; keep tight)
- Read/write/idle timeouts (conservative; avoid very short timeouts that break legitimate requests)
- Connection limits / rate limits at edge/WAF as defense-in-depth

Do not set proxy timeouts so low that they interrupt normal auth/task requests or graceful shutdown draining.

## 4. Database migrations

The application **does not auto-migrate on startup**. Run migrations as a controlled deployment step.

### Safe deployment sequence

1. **Backup / restore point:** confirm recent automated backup or PITR restore point (and retention meets policy).
2. **Connectivity check:** verify target DB connectivity/credentials from deployment environment.
3. **Review pending migrations:** `sqlx migrate info` (or equivalent release check) against target DB.
4. **Apply migrations:** run `sqlx migrate run` as a controlled release step (separate migration credentials if possible).
5. **Verify migration completion:** confirm expected migration version/state; check app health in staging first.
6. **Deploy backend:** roll out backend configured with same DB schema.
7. **Verify health:** `GET /health` returns 200; `GET /ready` returns 200 with DB up.
8. **Smoke test:** login, refresh, task CRUD, logout/logout-all (see checklist).

### Index migration note (`20261204120000_add_task_query_indexes.sql`)

The migration creates task indexes with ordinary `CREATE INDEX IF NOT EXISTS ...` statements. On small databases this is usually fine; on large/live production tables it may take locks and block writes. For large tables, use a separately designed online procedure (e.g. PostgreSQL `CREATE INDEX CONCURRENTLY`) run outside a transaction with operational monitoring/rollback plan. Do **not** modify the existing migration in place after it has been applied in environments; create a new reviewed migration/process if needed.

### Rollback

- Prefer forward-fix migrations.
- Use expand/contract for risky schema/data changes.
- Restore from backup/PITR only according to tested incident procedure and RPO/RTO.

## 5. Backups and disaster recovery

Recommendations (provider-neutral):

- Use managed PostgreSQL automated backups and/or PITR.
- Define and document RPO/RTO (business-driven).
- Encrypt backups at rest and in transit; restrict access.
- Retain backups per policy (e.g. daily + weekly/monthly) and protect against accidental deletion.
- Run periodic restore drills into isolated staging and verify:
  - schema/migrations present
  - users/tasks/refresh token data integrity (as expected)
  - application can start and pass smoke tests
- Document operator contacts/escalation and recovery decision flow.

Do not rely on untested backups.

## 6. Logging, monitoring, and alerting

### Current capabilities (confirmed)

- Structured-ish tracing logs via `tracing`/`tracing-subscriber` (`RUST_LOG`/env filter).
- HTTP request tracing layer (request/response spans/logs).
- `/health` liveness endpoint.
- `/ready` DB-readiness endpoint (`SELECT 1`).
- Active request counter and graceful shutdown logs.
- Refresh-token cleanup task logs.

### Not implemented (do not assume)

- No built-in Prometheus metrics endpoint.
- No distributed tracing export/OTel integration.
- No centralized log aggregation.
- No alerting/paging integration.
- No built-in backup/restore automation.

### Recommended monitoring/alerts

- Uptime checks: `/health` and `/ready`.
- API latency/error rates (especially 5xx, 401/403 spikes, 429 spikes).
- Auth signals: login failures, refresh failures, reuse detections (from logs).
- DB: connectivity, CPU/storage, connection count, slow queries, pool acquire timeouts.
- Host/container: CPU, memory, disk, restart loops.
- TLS/cert expiry.
- Backup job success and restore drill results.

## 7. Deployment verification checklist

### Pre-release (CI/local, already testable)

- [ ] Backend: `cargo fmt --check`, `cargo check`, `cargo test`, `cargo clippy -- -D warnings`, `cargo build --release`.
- [ ] Frontend: `npx tsc --noEmit`, `npm run lint`, `npm run build`.
- [ ] Migration files reviewed (including index migration impact).

### Staging/production deployment (real environment required)

- [ ] HTTPS certificate valid for frontend/backend domains.
- [ ] HTTP redirects to HTTPS.
- [ ] Backend not directly publicly reachable; only proxy/ingress can access it.
- [ ] `FRONTEND_ORIGINS` contains exact production frontend origin(s) only.
- [ ] CORS preflight/actual requests succeed only for allowed origin.
- [ ] Refresh cookie set with `HttpOnly`, `Secure`, expected `SameSite`, `Path=/auth`.
- [ ] Login, access-token auth, refresh rotation, logout, logout-all work.
- [ ] User-isolated task access enforced (no cross-user data access).
- [ ] `/health` returns 200; `/ready` returns 200 when DB is up and 503 when DB unavailable.
- [ ] Migration state is current.
- [ ] Trusted proxy headers sanitized; `TRUST_PROXY_HEADERS` matches deployment reality.
- [ ] Rate limits return 429 + `Retry-After` as expected.
- [ ] Request body/timeout limits at proxy do not break normal use.
- [ ] Backup exists and restore procedure has been tested.

### Trusted proxy / forwarded-header boundary (explicit)

- Supported assumption: backend is reachable only through a trusted reverse proxy; proxy sanitizes/overwrites forwarding headers; direct public access is blocked.
- Initial deployment should prefer a single sanitized client IP in `X-Forwarded-For` (or `X-Real-IP`).
- The current implementation uses the **rightmost** `X-Forwarded-For` value when `TRUST_PROXY_HEADERS=true` (then `X-Real-IP`, then socket peer IP). This is a narrow single-trusted-hop assumption and **does not reliably recover the original client IP from arbitrary multi-proxy chains**.
- Deployments with multiple trusted proxy hops require trusted-proxy-chain-aware handling or edge normalization to one trusted client IP before enabling `TRUST_PROXY_HEADERS`.
- Malformed/absent forwarding headers are ignored (or fall back safely to connect IP / `unknown` when connect IP is unavailable); arbitrary header strings are never used as rate-limit identities.

## 8. Known limitations

- **Process-local rate limiting:** limits are in-memory per process; not shared across instances. A spoofed/incorrect client-IP strategy can also reduce effectiveness.
- **Process-local cleanup scheduler:** refresh-token cleanup runs in each process; safe only as single-instance/simple deployment unless coordinated.
- **Access token in frontend localStorage:** convenient but XSS-sensitive; refresh token remains HttpOnly cookie.
- **No automatic JWT key rotation:** secret rotation requires operational planning and invalidates active access tokens.
- **No built-in distributed metrics/APM/log aggregation/alerting.**
- **No built-in backup/restore automation.**
- **No real production HTTPS/proxy environment verified in this repo.**
- **No multi-instance deployment validation.**
- **Readiness is DB-only:** `/ready` checks DB connectivity, not all dependencies.

## 9. Security boundary summary

- Enable `TRUST_PROXY_HEADERS=true` only behind a trusted reverse proxy that overwrites/sanitizes forwarding headers and when direct public backend access is blocked.
- Use exact `FRONTEND_ORIGINS` values (HTTPS origins in production).
- Use HTTPS in production; keep refresh cookie `Secure=true`.
- Prefer same-site subdomains with `SameSite=Lax`; cross-site cookie deployments require `SameSite=None; Secure` and explicit CSRF review.
- Never expose real secrets in docs, logs, or frontend bundles.


