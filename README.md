<p align="center">
  <img src="./assets/logo.png" width="160" alt="Rusjak Logo" />
</p>

<h1 align="center">rusjak</h1>

<p align="center">
  <strong>Production-ready Rust backend boilerplate</strong> — fast, type-safe, modular, and built for real-world scale.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-Edition%202024-EA580C?style=flat-square&logo=rust" alt="Rust Edition 2024" />
  <img src="https://img.shields.io/badge/Axum-0.8-0F172A?style=flat-square" alt="Axum 0.8" />
  <img src="https://img.shields.io/badge/PostgreSQL-SQLx%200.8-336791?style=flat-square&logo=postgresql&logoColor=white" alt="PostgreSQL" />
  <img src="https://img.shields.io/badge/Redis-0.27-DC382D?style=flat-square&logo=redis&logoColor=white" alt="Redis" />
  <img src="https://img.shields.io/badge/OpenAPI-Scalar-10B981?style=flat-square" alt="Scalar Docs" />
</p>

---

## 🧰 Tech Stack

| Layer | Technology | Purpose |
| :--- | :--- | :--- |
| **Language** | Rust (Edition 2024, `unsafe_code = "forbid"`) | Memory-safe, high-throughput native binary |
| **Web Framework** | `axum 0.8` + `tokio` | Async HTTP router, extractors & graceful shutdown |
| **Database** | PostgreSQL 16 + `sqlx 0.8` | Parameterized SQL queries, pool tuning & auto-migrations |
| **Cache & Locks** | Redis 7 (`redis 0.27`) + `dashmap` | RBAC cache, refresh tokens, `Idempotency-Key` & cache-aside |
| **Auth & Security** | `jsonwebtoken`, `argon2`, `secrecy`, `tower-http`, `tower_governor` | JWT + Refresh rotation, Argon2 hashing, OWASP Helmet, CORS, Rate Limit |
| **Validation** | `validator 0.20` | DTO request validation (`#[derive(Validate)]`) |
| **Excel & CSV** | `calamine 0.39`, `rust_xlsxwriter 0.84`, `csv` | Styled `.xlsx` templates, bulk import & CSV/XLSX export |
| **API Docs** | `utoipa 5` + `utoipa-scalar` | OpenAPI 3.1 + interactive Scalar UI (`/docs`) |
| **Observability** | `tracing`, `metrics`, `metrics-exporter-prometheus` | Structured JSON/pretty logs + Prometheus `/metrics` + Grafana |

---

## ✨ Features

- **Authentication & Security:** Register, Login, **JWT Bearer**, **Refresh Token Rotation** & **Logout** (Redis), **Argon2** password hashing, and `secrecy::SecretString` secret protection.
- **Fully Dynamic RBAC:** Database-driven `roles`, `permissions`, `menus`, `role_permissions`, and `user_roles` with Redis caching & automatic cache invalidation on updates/restores.
- **Reusable Base & Scaffolding:** `repositories::base` (`BaseRepo` soft-delete & bulk helpers), `prepare_list_query` (clamped pagination `1..=10,000`, SQLi-safe `ILIKE`, whitelist sort), `StorageProvider` (`LocalStorage` + path-traversal guard), & `make new-module NAME=product` generator.
- **Soft Delete & Bulk Multi-Action:** `deleted_at` support with restore endpoints and atomic selected-row `bulk-action` (`delete`, `restore`, `credit`, `debit`).
- **Excel & CSV Tooling:** Dynamic styled `.xlsx` import template generator (with `Instructions` sheet), multipart `.xlsx` bulk import (`calamine`), and `.xlsx`/`.csv` export (`rust_xlsxwriter`, `csv`).
- **System Backup, Restore & Audit Logs:** Portable JSON snapshot backup/restore inside a single atomic transaction, plus non-blocking async `audit_logs`.
- **Enterprise Reliability & Observability:**
  - **`Idempotency-Key` Middleware** (Redis + `DashMap` fallback) to prevent duplicate mutations/double-charges.
  - **Prometheus `/metrics`** (`http_requests_total`, `http_request_duration_seconds`) ready for Grafana.
  - **Rate Limiting** (`tower_governor`), **30s Timeout**, **Request ID** (`x-request-id`), and **JSON/Pretty Tracing**.
- **Interactive API Docs:** OpenAPI 3.1 + **Scalar UI** at `/docs`.

---

## 📁 Project Structure

```text
rusjak/
├── assets/
│   └── logo.png
├── .github/workflows/ci.yml      # fmt, clippy (-D warnings), cargo test
├── migrations/                   # Versioned PostgreSQL SQL migrations (0001..0007)
├── Cargo.toml                    # Dependencies & optimized [profile.release]
├── Dockerfile                    # Multi-stage slim production container
├── docker-compose.yml            # PostgreSQL 16 + Redis 7
├── Makefile                      # Dev, lint, test, build & pg_dump backup helpers
├── .env.example                  # Dev & Prod annotated configuration guide
└── src/
    ├── main.rs                   # Startup, DB/Redis, migrations, scheduler, tests
    ├── config.rs                 # Env loader + production JWT secret guard
    ├── telemetry.rs              # Dev pretty / Prod JSON structured logging
    ├── error.rs                  # Centralized AppError -> HTTP Status + JSON
    ├── state.rs                  # Shared AppState (PgPool, Redis, DashMap, Reqwest)
    ├── docs.rs                   # OpenAPI 3.1 schema + Bearer Auth registry
    ├── jobs/                     # Background cron scheduler (tokio-cron-scheduler)
    ├── middleware/               # AuthUser/AdminUser, Idempotency-Key, Prometheus
    ├── utils/                    # Query helpers, JWT, Argon2, XLSX/CSV, enums
    ├── models/                   # Domain structs, validated DTOs, ApiResponse<T>
    ├── repositories/             # Parameterized SQLx PostgreSQL queries
    ├── services/                 # Business logic & non-blocking audit recorder
    ├── handlers/                 # Axum HTTP handlers + utoipa docs
    └── routes/                   # Versioned /api/v1/* routers + middleware stack
```

---

## 🚀 Quick Start

```bash
# 1. Configure environment
cp .env.example .env

# 2. Start PostgreSQL & Redis (via Docker Compose)
make db-up

# 3. Run unit & HTTP router tests
make test

# 4. Start the API server
make dev
```

Once running, open:
- **Scalar API Docs:** `http://127.0.0.1:8080/docs`
- **Health Check:** `http://127.0.0.1:8080/health`
- **Prometheus Metrics:** `http://127.0.0.1:8080/metrics`

---

## 🔌 Core Endpoints

| Module | Method | Endpoint | Description |
| :--- | :--- | :--- | :--- |
| **System** | `GET` | `/health` | Service, PostgreSQL & Redis readiness check (`/health/ready`) |
| **System** | `GET` | `/health/live` | Lightweight liveness probe (Kubernetes / Docker) |
| **System** | `GET` | `/metrics` | Prometheus metrics (`http_requests_total`, duration) |
| **Auth** | `POST` | `/api/v1/auth/register` | Register user & assign default role |
| **Auth** | `POST` | `/api/v1/auth/login` | Login & receive JWT + Refresh Token |
| **Auth** | `POST` | `/api/v1/auth/refresh` | Rotate Refresh Token (Redis) |
| **Auth** | `POST` | `/api/v1/auth/logout` | Revoke Refresh Token |
| **Auth** | `GET` | `/api/v1/auth/me` | Current user, roles, permissions & accessible menus |
| **Pockets** | `GET` | `/api/v1/pockets` | Paginated list (`page`, `limit`, `search`, `sortBy`, `sortDir`) |
| **Pockets** | `POST` | `/api/v1/pockets` | Create pocket (supports `Idempotency-Key`) |
| **Pockets** | `POST` | `/api/v1/pockets/{id}/debit` | Atomic debit (supports `Idempotency-Key`) |
| **Pockets** | `DELETE` | `/api/v1/pockets/{id}` | Soft delete (`deleted_at`) |
| **Pockets** | `POST` | `/api/v1/pockets/{id}/restore` | Restore soft-deleted pocket |
| **Pockets** | `POST` | `/api/v1/pockets/bulk-action` | Multi-row `delete`, `restore`, `credit`, `debit` |
| **Pockets** | `GET` | `/api/v1/pockets/import-template` | Download styled `.xlsx` import template |
| **Pockets** | `POST` | `/api/v1/pockets/import` | Bulk import from `.xlsx` (`multipart/form-data`) |
| **Pockets** | `GET` | `/api/v1/pockets/export` | Export active pockets (`?format=xlsx\|csv`) |
| **RBAC** | `GET` | `/api/v1/rbac/menus/my` | Dynamic sidebar menus for current user |
| **RBAC** | `*` | `/api/v1/rbac/roles`, `/permissions`, `/menus` | Dynamic role, permission & menu management |
| **Users** | `*` | `/api/v1/users` | Admin CRUD, soft delete, restore & bulk actions |
| **Backup** | `GET/POST` | `/api/v1/system/backup`, `/restore` | Full JSON backup & atomic restore |
| **Audit** | `GET` | `/api/v1/system/audit-logs` | Paginated system audit trail |

---

## 🛠️ Commands

```bash
make dev          # Run development server
make test         # Run unit & router integration tests
make lint         # Run clippy (-D warnings)
make fmt          # Format code with rustfmt
make build        # Build stripped LTO release binary
make db-backup    # Dump PostgreSQL database to backups/
make db-restore FILE=backups/rusjak_....sql
make new-module NAME=product  # Scaffold migration + model/repo/service/handler/route
```

---

## 🔄 Request Lifecycle

```text
HTTP Request
  ├── SetRequestId / PropagateRequestId (x-request-id)
  ├── CORS + TraceLayer + 30s TimeoutLayer
  ├── GovernorLayer (Rate limit: 10 req/s, burst 30 per IP)
  ├── Prometheus Metrics (http_requests_total & duration histogram)
  ├── Idempotency-Key Guard (Redis / DashMap replay on POST/PUT/PATCH)
  └── Router (/api/v1/*)
        └── Handler (AuthUser JWT -> RBAC authorize("perm:code"))
              └── Service (DTO Validator + Business Logic + Async Audit Log)
                    └── Repository (Parameterized SQLx + BaseRepo)
                          └── PostgreSQL / Redis
```

---

## 💡 Usage Examples & Login Flow

### 1. Register & Login (Get `accessToken` + `refreshToken`)
```bash
# Register a new account (automatically assigned default `user` role)
curl -X POST http://127.0.0.1:8080/api/v1/auth/register \
  -H "Content-Type: application/json" \
  -d '{"name":"Zaqi","email":"zaqi@example.com","password":"password123"}'

# Login (5 failed attempts triggers a 5-minute 429 lockout)
curl -X POST http://127.0.0.1:8080/api/v1/auth/login \
  -H "Content-Type: application/json" \
  -d '{"email":"zaqi@example.com","password":"password123"}'
```

### 2. Fetch Profile, Permissions (`can()`) & Dynamic Menus
```bash
curl http://127.0.0.1:8080/api/v1/auth/me \
  -H "Authorization: Bearer <ACCESS_TOKEN>"
# Returns: { user, roles, permissions: ["pockets:read", ...], menus: [...] }
```

### 3. Refresh Token & Logout
```bash
# Rotate refresh token (old token is invalidated immediately)
curl -X POST http://127.0.0.1:8080/api/v1/auth/refresh \
  -H "Content-Type: application/json" \
  -d '{"refreshToken":"<REFRESH_TOKEN>"}'

# Logout (revokes refresh token in Redis)
curl -X POST http://127.0.0.1:8080/api/v1/auth/logout \
  -H "Authorization: Bearer <ACCESS_TOKEN>" \
  -H "Content-Type: application/json" \
  -d '{"refreshToken":"<REFRESH_TOKEN>"}'
```

### 4. Promote an Admin User (Local Dev)
```bash
psql -h 127.0.0.1 -U zaq -d rusjak_dev -c \
  "INSERT INTO user_roles (user_id, role_id) SELECT u.id, r.id FROM users u, roles r WHERE u.email='zaqi@example.com' AND r.slug='admin' ON CONFLICT DO NOTHING;"
```

### 5. Idempotent Transaction (Anti Double-Charge)
```bash
curl -X POST http://127.0.0.1:8080/api/v1/pockets/<POCKET_ID>/debit \
  -H "Authorization: Bearer <ACCESS_TOKEN>" \
  -H "Idempotency-Key: txn-20261203-001" \
  -H "Content-Type: application/json" \
  -d '{"amount":17000}'
# Retrying with the same Idempotency-Key returns `x-idempotent-replayed: true`
```

### 6. Paginated Search, Sort & Bulk XLSX Import
```bash
# Search + sort
curl "http://127.0.0.1:8080/api/v1/pockets?page=1&limit=10&search=Zaqi&sortBy=balance&sortDir=desc" \
  -H "Authorization: Bearer <ACCESS_TOKEN>"

# Download styled XLSX template & bulk import
curl -o template.xlsx -H "Authorization: Bearer <ACCESS_TOKEN>" http://127.0.0.1:8080/api/v1/pockets/import-template
curl -X POST -H "Authorization: Bearer <ACCESS_TOKEN>" -F "file=@template.xlsx" http://127.0.0.1:8080/api/v1/pockets/import
```

---

## 🗄️ Database & RBAC ERD

```mermaid
erDiagram
    users ||--o{ user_roles : has
    roles ||--o{ user_roles : assigned_to
    roles ||--o{ role_permissions : grants
    permissions ||--o{ role_permissions : belongs_to
    permissions ||--o{ menus : guards
    users ||--o{ pockets : owns
    users ||--o{ audit_logs : triggers
```

---

## 🛡️ Production & Security Notes

- **Fail-Fast Config:** Setting `APP_ENV=production` enforces a 32+ char `JWT_SECRET` (refuses startup on default/weak secrets).
- **SQL Injection Proof:** All queries use parameterized `$1..$n` bindings; `ORDER BY` columns are strictly whitelisted via `resolve_sort`; `ILIKE` wildcards are escaped via `sanitize_like_search`.
- **Docker Production Build:** `docker build -t rusjak:latest .` produces a minimal `debian:bookworm-slim` image with a stripped LTO binary.
- **Grafana / Prometheus Scrape:** Point Prometheus at `GET /metrics` (`scrape_interval: 15s`).

---

## 👨‍💻 Author & License

- **Author:** **Akhmad Zaqi Riyadi**
- **License:** [MIT](./LICENSE)
