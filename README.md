# TaskFlow (Rust Task Manager v2)

TaskFlow is a full-stack task manager with a React + TypeScript frontend and a Rust (Axum) + PostgreSQL backend. It supports authenticated task CRUD, filtering/sorting/pagination, dashboard stats, profile management, and secure refresh-token session handling.

## Main features

- User registration/login with JWT access tokens + HttpOnly refresh-cookie sessions
- Refresh-token rotation, reuse detection (family revocation), logout/logout-all
- Task CRUD with search, status/priority filters, sorting, and pagination
- Dashboard task statistics and recent tasks
- Profile view/update (username) and theme preference (light/dark/system)
- Health/readiness endpoints and graceful backend shutdown
- Process-local auth rate limiting and refresh-token cleanup job

## Tech stack

- **Frontend:** React 19, TypeScript, Vite, Tailwind CSS v4, React Router, Axios, Sonner
- **Backend:** Rust (edition 2024), Axum, SQLx, PostgreSQL, Tokio, Argon2, jsonwebtoken
- **DB:** PostgreSQL + SQLx migrations

## Architecture (actual)

```mermaid
flowchart LR
  U[Browser / React SPA] -->|HTTPS/HTTP JSON + Bearer access token| API[Axum Router]
  U <-->|HttpOnly refresh cookie /auth/*| API
  API --> MW[Middleware: CORS/trace/rate-limit/auth/request-metrics]
  MW --> H[Domain Handlers]
  H --> S[Domain Services]
  S --> R[Repositories (SQLx)]
  R --> DB[(PostgreSQL)]
```

```mermaid
sequenceDiagram
  participant B as Browser (React/Axios)
  participant A as Axum API
  participant D as PostgreSQL
  B->>A: POST /auth/login (credentials)
  A->>D: verify user + store refresh token hash
  A-->>B: access_token JSON + Set-Cookie refresh_token (HttpOnly)
  B->>A: GET /tasks (Authorization: Bearer access token)
  A->>D: user-scoped query
  A-->>B: task data
  B->>A: POST /auth/refresh (cookie, Origin required)
  A->>D: rotate refresh token atomically / reuse detection
  A-->>B: new access_token + rotated refresh cookie
```

## Repository structure

```text
.
├── README.md
├── rust-task-api/              # Rust/Axum backend
│   ├── README.md
│   ├── .env.example
│   ├── migrations/             # SQLx migrations
│   ├── docs/API.md             # API reference (implemented endpoints)
│   └── src/
│       ├── config/             # env/config + DB pool
│       ├── domains/            # auth/tasks domain logic (handlers/services/repositories/models)
│       ├── middleware/         # auth + request metrics
│       ├── routes/             # router + health/readiness
│       └── shared/             # errors, extractors, rate limit, app state
└── task-manager-frontend/      # React/Vite frontend
    ├── README.md
    ├── .env.example
    └── src/
        ├── components/         # UI/dashboard/task/layout components
        ├── context/            # auth + theme providers
        ├── pages/              # route pages
        ├── routes/             # route guards and route map
        ├── services/           # Axios API client + auth/task services
        ├── types/              # API/domain TS types
        └── utils/              # small shared helpers
```

## Prerequisites

- Node.js + npm (for frontend)
- Rust toolchain (stable, supports Rust 2024 edition used by backend)
- PostgreSQL (local or remote)
- `sqlx-cli` (optional but recommended for migrations)

## Setup

### 1) Backend

```bash
cd rust-task-api
cp .env.example .env   # Windows PowerShell: Copy-Item .env.example .env
```

Edit `.env` with real local values (at minimum `DATABASE_URL` and a strong `JWT_SECRET`).

Create databases (example names used by this project):

```sql
CREATE DATABASE rust_task_manager;
CREATE DATABASE rust_task_manager_test;
```

Run migrations:

```bash
cargo install sqlx-cli --no-default-features --features postgres
sqlx migrate run
```

Start API:

```bash
cargo run
```

Backend default: `http://127.0.0.1:3000`

### 2) Frontend

```bash
cd task-manager-frontend
cp .env.example .env   # Windows PowerShell: Copy-Item .env.example .env
npm install
npm run dev
```

Frontend default: `http://localhost:5173`

Set `VITE_API_URL` to the backend URL (default `http://127.0.0.1:3000`).

## Environment configuration

- Backend: `rust-task-api/.env.example` (source of truth for backend env vars)
- Frontend: `task-manager-frontend/.env.example`

Important:
- Do not commit real `.env` files or secrets.
- `JWT_SECRET` is required and must be strong/random (see backend docs).
- For local browser HTTP development, backend `REFRESH_COOKIE_SECURE=false` is typically required.

## Verification / tests

Backend (`rust-task-api`):

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Frontend (`task-manager-frontend`):

```bash
npx tsc --noEmit
npm run lint
npm run build
```

## Production deployment

See [`rust-task-api/docs/PRODUCTION_DEPLOYMENT.md`](rust-task-api/docs/PRODUCTION_DEPLOYMENT.md). The backend serves plain HTTP and must run behind a trusted HTTPS reverse proxy in production.

## Troubleshooting

- **Login/refresh cookie not set locally:** ensure frontend uses `VITE_API_URL` matching backend origin, backend `FRONTEND_ORIGINS` includes frontend origin, and `REFRESH_COOKIE_SECURE=false` for HTTP local dev.
- **CORS/origin errors on refresh/logout:** cookie-auth endpoints require `Origin` allowed by `FRONTEND_ORIGINS`.
- **Backend fails at startup:** check `DATABASE_URL`, DB availability, and `JWT_SECRET`/auth env validation.
- **Migrations not applied:** run `sqlx migrate run` in `rust-task-api`.
- **401s after token expiry:** frontend should auto-refresh once via cookie; if refresh fails/reuse detected, user must sign in again.

## Detailed docs

- Backend: [`rust-task-api/README.md`](rust-task-api/README.md)
- Backend API reference: [`rust-task-api/docs/API.md`](rust-task-api/docs/API.md)
- Frontend: [`task-manager-frontend/README.md`](task-manager-frontend/README.md)
