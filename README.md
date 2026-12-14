# Rust Task Management API + React frontend

A local full-stack assignment implementation using Rust stable (edition 2021), Axum, Tokio, PostgreSQL, SQLx migrations, Argon2, email OTP, JWT, Moka per-user caching, OpenAPI/Swagger, and React + Vite + TypeScript.

## Architecture

```text
frontend/                 React + Vite + TypeScript
src/main.rs               Axum routes, startup, Swagger, CORS, tracing
src/config.rs             Environment configuration and validation
src/state.rs              Shared DB pool, development mail log, task cache
src/auth.rs               Argon2, OTP generation, JWT issue/validation
src/email.rs              Console OTP in development; SMTP outside development
src/handlers.rs           Seed, login, 2FA, task creation/assignment/listing
src/models.rs             Serde request/response DTOs
src/error.rs              thiserror application errors -> JSON HTTP errors
migrations/               PostgreSQL schema
```

## Requirements

- Rust stable and Cargo
- Docker + Docker Compose
- Node.js 20+ and npm

## Backend setup

```bash
cp .env.example .env
docker compose up -d postgres
cargo run
```

The API runs at `http://127.0.0.1:3000`. SQLx migrations run automatically at startup.

## Frontend setup

In another terminal:

```bash
cd frontend
npm install
npm run dev
```

Open `http://127.0.0.1:5173`. The frontend calls `http://127.0.0.1:3000` by default. Override with `VITE_API_URL` if needed.

## Local validation accounts

The seed endpoint creates or refreshes these accounts from `.env`:

| Role | Email | Default local password |
|---|---|---|
| Admin | `admin@example.com` | `ChangeThisAdminPassword123!` |
| Staff (James Bond) | `jamesbond@example.com` | `ChangeThisJamesPassword123!` |

Change these local-only values in `.env` if desired. Do not use sample passwords in production.

## Required workflow using curl

### 1. Seed users

```bash
curl -X POST http://127.0.0.1:3000/seed/users
```

### 2. Admin login (returns challenge, never JWT)

```bash
curl -X POST http://127.0.0.1:3000/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"ChangeThisAdminPassword123!"}'
```

Copy `login_challenge_id` from the response. Read the OTP from the API console output or:

```bash
curl http://127.0.0.1:3000/dev/email-logs/latest
```

The development email log is in-memory and only enabled when `APP_ENV=development` or `test`. The persisted `email_logs` table stores only the Argon2 hash, never the plaintext OTP.

### 3. Verify Admin 2FA

```bash
curl -X POST http://127.0.0.1:3000/auth/verify-2fa \
  -H 'Content-Type: application/json' \
  -d '{"login_challenge_id":"ADMIN_CHALLENGE_UUID","code":"ADMIN_OTP"}'
```

Save `access_token` as `ADMIN_TOKEN`. OTPs expire in exactly five minutes, are one-time, and have a configurable attempt limit.

### 4. Create exactly five tasks

Run the following five requests. Each successful response contains its task `id`:

```bash
curl -X POST http://127.0.0.1:3000/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Prepare API design","description":"Review endpoint contracts","priority":"high"}'
curl -X POST http://127.0.0.1:3000/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Implement authentication","description":"Implement login and 2FA","priority":"medium"}'
curl -X POST http://127.0.0.1:3000/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Write integration tests","description":"Cover auth and task flows","priority":"low"}'
curl -X POST http://127.0.0.1:3000/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Review database schema","description":"Check indexes and constraints","priority":"medium"}'
curl -X POST http://127.0.0.1:3000/tasks -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' -d '{"title":"Update documentation","description":"Document local setup","priority":"low"}'
```

### 5. Assign exactly three tasks to James Bond

Choose three of the five returned UUIDs:

```bash
curl -X POST http://127.0.0.1:3000/tasks/assign \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"task_ids":["TASK_UUID_1","TASK_UUID_2","TASK_UUID_3"]}'
```

The API rejects requests with other than three unique IDs. It performs the assignment in one transaction and does not partially assign if an ID is invalid or already assigned.

### 6. James Bond login and 2FA

```bash
curl -X POST http://127.0.0.1:3000/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"jamesbond@example.com","password":"ChangeThisJamesPassword123!"}'

curl http://127.0.0.1:3000/dev/email-logs/latest

curl -X POST http://127.0.0.1:3000/auth/verify-2fa \
  -H 'Content-Type: application/json' \
  -d '{"login_challenge_id":"JAMES_CHALLENGE_UUID","code":"JAMES_OTP"}'
```

Save the returned token as `JAMES_BOND_TOKEN`.

### 7. Confirm James Bond is forbidden from creating tasks

```bash
curl -i -X POST http://127.0.0.1:3000/tasks \
  -H "Authorization: Bearer $JAMES_BOND_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"title":"Must be rejected"}'
```

Expected HTTP status: **403 Forbidden**.

### 8. Final validation response

```bash
curl -i http://127.0.0.1:3000/tasks/view-my-tasks \
  -H "Authorization: Bearer $JAMES_BOND_TOKEN"
```

Expected shape (UUIDs and timestamps are generated; task values come from PostgreSQL):

```json
{
  "user": {"email":"jamesbond@example.com","role":"staff"},
  "tasks": [
    {"id":"...","title":"Prepare API design","description":"Review endpoint contracts","status":"todo","priority":"high","assigned_to":"jamesbond@example.com","created_by":"admin@example.com","created_at":"...","updated_at":"..."},
    {"id":"...","title":"Implement authentication","description":"Implement login and 2FA","status":"todo","priority":"medium","assigned_to":"jamesbond@example.com","created_by":"admin@example.com","created_at":"...","updated_at":"..."},
    {"id":"...","title":"Write integration tests","description":"Cover auth and task flows","status":"todo","priority":"low","assigned_to":"jamesbond@example.com","created_by":"admin@example.com","created_at":"...","updated_at":"..."}
  ],
  "summary": {"total_assigned_tasks":3},
  "cache": {"hit":false}
}
```

Call the same GET request again. It returns the same tasks with `"cache":{"hit":true}`. Assignment invalidates James Bond's user cache. The response is built from the PostgreSQL query on a cache miss and from a per-user in-memory cache on a hit.

## One-command end-to-end validation

For a repeatable run, start with an empty local database (this assignment flow creates five new tasks). If you want to reset the Docker database, run `docker compose down -v` and then `docker compose up -d postgres`. With the backend running, `curl` and `jq` installed, run from the project root:

```bash
./scripts/validate-workflow.sh
```

The script seeds both users, completes both 2FA flows using the development OTP endpoint, creates five tasks, assigns three, asserts the staff create request returns HTTP 403, and asserts the first and second task-list requests return cache MISS then HIT. It writes the actual dynamic responses to `validation-output.json`. Paste the actual `first_request` and `second_request` objects from that file into the final validation section before submitting.

## Frontend workflow

1. Click **Seed users**.
2. Sign in as Admin and click **Get local code** after the login challenge is returned.
3. Verify the code.
4. Create five tasks in the Admin workspace. The UI prevents creating more than five in that session.
5. Select exactly three and click **Assign selected tasks**.
6. Sign out. Change the login email/password to James Bond's credentials and complete 2FA.
7. Click **Refresh tasks**. The UI renders the task array and cache metadata returned by the API.
8. The backend rejects task creation for staff with HTTP 403 regardless of frontend controls.

## API endpoints

| Method | Path | Auth | Description |
|---|---|---|---|
| POST | `/seed/users` | Development only | Create/refresh Admin and James Bond |
| POST | `/auth/login` | Public | Password check; creates 2FA challenge only |
| GET | `/dev/email-logs/latest` | Development only | Latest local OTP event |
| POST | `/auth/verify-2fa` | Public | Consume OTP and issue JWT |
| POST | `/tasks` | Admin | Create task |
| POST | `/tasks/assign` | Admin | Assign exactly three task IDs to James Bond |
| GET | `/tasks/view-my-tasks` | JWT | Return current user's assigned tasks and cache metadata |
| GET | `/health` | Public | Health check |

Swagger UI: `http://127.0.0.1:3000/swagger-ui`.

## Tests and quality checks

```bash
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Unit tests cover OTP formatting and Argon2 password verification. Complete workflow validation requires a running PostgreSQL instance; follow the curl sequence above or use Swagger UI. A CI workflow and DB-backed end-to-end test suite should be added before production deployment.

## Cache and deployment limitations

Moka is an in-process cache suitable for this single-instance local assignment. It is not shared between multiple API replicas; use Redis for horizontal scaling. Cache invalidation is done for James Bond after assignment. Add equivalent invalidation to any future task update/delete/reassignment endpoint.

The browser stores the access token in `localStorage` for this local demo. For a production browser app, prefer secure, HttpOnly, SameSite cookies and CSRF protections. Configure restrictive CORS origins, TLS, secrets management, login rate limiting, and SMTP credentials before deployment. The development OTP endpoint must never be enabled in production.

## AI_USAGE.md

See [`AI_USAGE.md`](./AI_USAGE.md). Update it with the exact tools used and any manual changes before submitting.
