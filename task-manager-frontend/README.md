# TaskFlow Frontend (React + TypeScript)

Frontend for the TaskFlow task manager. It uses cookie-backed refresh sessions (HttpOnly cookie handled by backend) plus an in-memory/localStorage access token for API Authorization headers.

## Requirements

- Node.js + npm
- Running backend API (see `../rust-task-api/README.md`)

## Setup

```bash
cd task-manager-frontend
cp .env.example .env   # Windows PowerShell: Copy-Item .env.example .env
npm install
npm run dev
```

Vite dev server default: `http://localhost:5173`

## Environment variables

See `.env.example`.

| Variable | Required | Description |
|---|---|---|
| `VITE_API_URL` | Yes | Backend base URL (e.g. `http://127.0.0.1:3000`). Used by Axios as `baseURL`. |

Notes:
- Vite only exposes env vars prefixed with `VITE_`.
- The backend must allow the frontend origin via `FRONTEND_ORIGINS` and CORS credentials.
- For local HTTP development, backend refresh cookie must be non-Secure (`REFRESH_COOKIE_SECURE=false`).

## Scripts

```bash
npm run dev      # start Vite dev server
npm run build    # typecheck (tsc -b) + production build
npm run lint     # ESLint
npm run preview  # preview production build
```

Verification used in this project:

```bash
npx tsc --noEmit
npm run lint
npm run build
```

## App structure

```text
src/
├── components/        # UI and feature components (tasks, dashboard, layout, ui primitives)
├── context/           # AuthContext/ThemeContext providers + hooks
├── layouts/           # Dashboard layout (sidebar/topbar/content shell)
├── pages/             # Route pages (auth, dashboard, tasks, profile, not found)
├── routes/            # AppRoutes + ProtectedRoute/PublicOnlyRoute guards
├── services/          # Axios client + auth/task API services
├── types/             # TypeScript API/domain types
└── utils/             # small helpers (errors, debounce, redirects, etc.)
```

## Routing and route guards

Defined in `src/routes/AppRoutes.tsx`.

- Public-only routes (`PublicOnlyRoute`): `/login`, `/register` (redirect authenticated users to `/dashboard`)
- Protected routes (`ProtectedRoute`): `/dashboard`, `/tasks`, `/profile` (redirect unauthenticated users to `/login`, preserving intended destination)
- Fallback: `*` -> Not Found page
- Root `/` redirects to `/dashboard`

Route pages are lazy-loaded with `React.lazy` + `Suspense` for route-level code splitting.

## Authentication/session behavior

### Token model
- **Access token (JWT)**: stored in `localStorage` key `task_manager_token`; attached as `Authorization: Bearer <token>` by Axios interceptor.
- **Refresh token**: HttpOnly cookie managed by backend (not readable by JS). Axios is configured with `withCredentials: true`.

### Session restoration (app load)
`AuthProvider`:
1. If an access token exists, calls `GET /auth/me`.
2. If missing/expired (401), attempts `POST /auth/refresh` (cookie-based), then retries `GET /auth/me`.
3. If refresh fails with 401, clears local auth state (unauthenticated).
4. Network errors during restore show a non-destructive error toast and leave user signed out locally.

### Refresh coordination (Axios)
`src/services/api.ts` handles:
- single-flight refresh (shared promise) to avoid parallel refresh storms
- stale-token 401 retry once per request (`_staleRetried`)
- refresh endpoint exclusion (`/auth/refresh`, `/auth/login`, `/auth/register`)
- cross-tab coordination using Web Locks when available (`taskflow-auth-refresh`), with BroadcastChannel + storage fallback
- session epoch guards to ignore stale refresh results after logout/session switch
- dispatches auth events (`auth:unauthorized`, `auth:logout`) for context handling

### Logout behavior
- `logout()`: calls `POST /auth/logout` best-effort, then always clears local state and redirects to login.
- `logoutAll()`: calls `POST /auth/logout-all` (bearer auth). On failure, local device is still signed out and a warning is shown.
- Registration performs a best-effort logout cleanup after successful register to avoid leaving an authenticated browser session behind.

## API services

- `src/services/api.ts`: Axios instance, interceptors, token storage/refresh coordination
- `src/services/authServices.ts`: register/login/refresh/me/profile/logout/logout-all
- `src/services/taskService.ts`: task list/stats/create/update/patch/delete

`VITE_API_URL` is required; requests default to JSON and send cookies (`withCredentials`).

## Task state / UI behavior

`src/pages/Tasks.tsx` is the task page controller:
- server-backed filters/search/sort/pagination via query params
- debounced search (`useDebouncedValue`, 350ms)
- request cancellation (`AbortController`) + active-request guards to ignore stale responses
- optimistic completion toggle with per-task in-flight ref lock and rollback on failure
- separate handling for list-fetch errors vs mutation errors
- reloads current list after create/update/delete; corrects empty-page edge case

`src/pages/Dashboard.tsx` loads stats and recent tasks in parallel and renders partial data when one request fails.

## Theme and responsiveness

- `ThemeContext` supports `light | dark | system`, persisted in `localStorage` (`task_manager_theme`)
- Applies `dark` class + `data-theme` + `color-scheme` on `<html>`
- Responds to system theme changes (when `system` selected) and cross-tab storage changes
- Layout/components use responsive Tailwind classes for mobile/desktop

## Accessibility notes (implemented)

- Semantic landmarks (`header`, `nav`, `main`) and skip link in dashboard layout
- Route-change focus management for main content
- Labels/error associations for form fields; alert/status live regions in key flows
- Keyboard-accessible dialogs/menus (Escape, focus handling) and visible focus styles
- Accessible task status controls (`aria-pressed`) and loading states (`aria-busy`/status)

## Build / preview

```bash
npm run build
npm run preview
```

The production build outputs static assets to `dist/`.
