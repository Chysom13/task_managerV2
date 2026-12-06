# API Reference (Implemented)

Base URL (local default): `http://127.0.0.1:3000`

All JSON responses use `Content-Type: application/json`.

## Error format

Errors return a JSON body:

```json
{ "message": "..." }
```

Validation/extraction failures may return messages like `Invalid JSON request body` or `Invalid query parameters`.
Unexpected server errors return `500` with message `An internal server error occurred`.

## Auth model

- **Protected endpoints** require `Authorization: Bearer <access_token>`.
- **Access token** is a JWT (short-lived; configured by backend env).
- **Refresh token** is an opaque token stored in an HttpOnly cookie (default name `refresh_token`, path `/auth`).
- Refresh token is rotated on successful refresh. Reuse of a revoked/replaced/expired refresh token revokes the token family.
- Cookie-auth endpoints (`POST /auth/refresh`, `POST /auth/logout`, `POST /auth/logout-all`) require an `Origin` header that matches `FRONTEND_ORIGINS`. Missing/invalid origin returns `403`.

## Endpoints

### Health / readiness

#### `GET /health`
- **Auth:** none
- **Success `200`:**
```json
{ "status": "ok" }
```

#### `GET /ready`
- **Auth:** none
- **Success `200`:**
```json
{ "status": "ready", "database": "up" }
```
- **Not ready `503`:**
```json
{ "status": "not_ready", "database": "down" }
```

### Auth

#### `POST /auth/register`
Creates a user. Also creates a refresh-token session cookie and returns an access token (frontend may immediately clear the session depending on UX flow).

- **Auth:** none
- **Origin required:** no (not cookie-authenticated)
- **Rate limited:** yes (`register`)
- **Body:**
```json
{
  "username": "jane_doe",
  "email": "jane@example.com",
  "password": "strong-password"
}
```
- **Validation/constraints (server-enforced):**
  - `username`: trimmed/lowercased, 3-30 chars, `[a-z0-9_]+`
  - `email`: trimmed/lowercased, valid basic format, max 255 chars
  - `password`: 8-128 chars
- **Success `201`:** sets `Set-Cookie` refresh cookie and returns
```json
{
  "access_token": "<jwt>",
  "token_type": "Bearer",
  "expires_in": 900,
  "user": { "id": 1, "username": "jane_doe", "email": "jane@example.com" }
}
```
- **Common errors:** `400` validation, `409` username/email conflict, `429` rate limited

#### `POST /auth/login`
- **Auth:** none
- **Rate limited:** yes (`login` + per-account failure limiter)
- **Body:**
```json
{ "email": "jane@example.com", "password": "strong-password" }
```
- **Success `200`:** sets refresh cookie and returns same shape as register
- **Common errors:** `400` invalid body, `401` invalid credentials, `429` rate limited

#### `POST /auth/refresh`
Rotates refresh cookie and returns a new access token.

- **Auth:** refresh cookie (HttpOnly)
- **Origin required:** yes (`FRONTEND_ORIGINS`)
- **Rate limited:** yes (`refresh`)
- **Body:** empty
- **Success `200`:** sets new refresh cookie and returns
```json
{ "access_token": "<jwt>", "token_type": "Bearer" }
```
- **Common errors:** `401` missing/invalid/expired/reused refresh token, `403` missing/invalid origin, `429` rate limited

#### `POST /auth/logout`
Revokes current refresh-token family (if cookie present) and clears cookie.

- **Auth:** refresh cookie context (no bearer required)
- **Origin required:** yes
- **Rate limited:** yes (`logout`)
- **Body:** empty
- **Success `200`:** clears refresh cookie
```json
{ "message": "Logged out" }
```
- **Common errors:** `403` missing/invalid origin, `429` rate limited

#### `GET /auth/me`
- **Auth:** Bearer access token
- **Success `200`:**
```json
{ "id": 1, "username": "jane_doe", "email": "jane@example.com" }
```
- **Common errors:** `401` missing/invalid/expired token

#### `PATCH /auth/profile`
Updates username.

- **Auth:** Bearer access token
- **Body:**
```json
{ "username": "new_name" }
```
- **Success `200`:** returns profile (same shape as `/auth/me`)
- **Common errors:** `400` validation, `401` unauthorized, `409` username taken

#### `POST /auth/logout-all`
Revokes all refresh tokens for the authenticated user and clears current cookie.

- **Auth:** Bearer access token + allowed `Origin`
- **Rate limited:** yes (`logout_all`)
- **Body:** empty
- **Success `200`:** clears refresh cookie
```json
{ "message": "Logged out from all sessions" }
```
- **Common errors:** `401` unauthorized, `403` missing/invalid origin, `429` rate limited

### Tasks (all require Bearer auth)

#### `GET /tasks`
Returns paginated tasks for the authenticated user.

- **Query params (all optional):**
  - `page` (default `1`, min `1`)
  - `limit` (default `10`, min `1`, max `100`)
  - `search` (title, case-insensitive `ILIKE %...%`)
  - `completed` (`true`/`false`)
  - `priority` (`low` | `medium` | `high`)
  - `sort_by` (`id` | `title` | `priority` | `completed`, default `id`)
  - `sort_order` (`asc` | `desc`, default `asc`)
- **Success `200`:**
```json
{
  "data": [
    { "id": 1, "title": "Buy milk", "priority": "high", "completed": false }
  ],
  "pagination": {
    "current_page": 1,
    "per_page": 10,
    "total_items": 1,
    "total_pages": 1
  }
}
```
- **Common errors:** `400` invalid query/pagination, `401` unauthorized

#### `POST /tasks`
- **Body:**
```json
{ "title": "Buy milk", "priority": "high" }
```
- **Validation:** title is trimmed, must not be empty, max 255 chars; priority required
- **Success `201`:**
```json
{ "id": 1, "title": "Buy milk", "priority": "high", "completed": false }
```
- **Common errors:** `400` validation, `401` unauthorized

#### `GET /tasks/stats`
- **Success `200`:**
```json
{
  "total_tasks": 10,
  "completed_tasks": 4,
  "pending_tasks": 6,
  "high_priority_tasks": 2
}
```

#### `PUT /tasks/{id}`
Full update.

- **Body:**
```json
{ "title": "Updated", "priority": "medium", "completed": true }
```
- **Success `200`:** updated task object
- **Common errors:** `400` invalid body, `401` unauthorized, `404` not found (or not owned)

#### `PATCH /tasks/{id}`
Partial update (at least one field required).

- **Body examples:**
```json
{ "completed": true }
```
```json
{ "title": "Renamed", "priority": "low" }
```
- **Success `200`:** updated task object
- **Common errors:** `400` invalid/empty patch, `401` unauthorized, `404` not found (or not owned)

#### `DELETE /tasks/{id}`
- **Success `204`:** no body
- **Common errors:** `401` unauthorized, `404` not found (or not owned)

## Rate limiting responses

When rate-limited, API returns `429`:

```json
{ "message": "Too many login attempts. Please try again later." }
```

Response includes `Retry-After` header (seconds). Limits are process-local and configurable via env vars.

## CORS / cookies (frontend integration)

- Backend uses explicit CORS allowlist from `FRONTEND_ORIGINS` and allows credentials.
- Frontend must send requests with credentials (`withCredentials: true`) for refresh/logout cookie flow.
- For browser-based local HTTP development, set `REFRESH_COOKIE_SECURE=false` on backend so cookies can be set over HTTP.
