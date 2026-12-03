#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 1 ] || [ -z "$1" ]; then
  echo "Usage: $0 <module_name_snake_case>"
  exit 1
fi

MOD=$(echo "$1" | tr '[:upper:]' '[:lower:]' | tr '-' '_')
STRUCT=$(echo "$MOD" | awk -F'_' '{for(i=1;i<=NF;i++) printf toupper(substr($i,1,1)) substr($i,2)}')
TABLE="${MOD}s"
TS=$(date +%Y%m%d%H%M%S)

for dir in src/models src/repositories src/services src/handlers src/routes migrations; do
  mkdir -p "$dir"
done

cat > "migrations/${TS}_create_${TABLE}.sql" <<SQL
CREATE TABLE IF NOT EXISTS ${TABLE} (
    id UUID PRIMARY KEY,
    name VARCHAR(100) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ
);
SQL

cat > "src/models/${MOD}.rs" <<RUST
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Clone, Debug, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ${STRUCT} {
    pub id: Uuid,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Create${STRUCT}Request {
    #[validate(length(min = 1, max = 100, message = "Name must be 1-100 characters"))]
    pub name: String,
}
RUST

cat > "src/repositories/${MOD}.rs" <<RUST
use sqlx::PgPool;
use uuid::Uuid;

use crate::{models::${MOD}::${STRUCT}, repositories::base, utils::query::PageBounds};

const COLS: &str = "id, name, created_at, updated_at, deleted_at";

pub async fn find_paginated(
    pool: &PgPool,
    search: Option<&str>,
    sort_col: &str,
    sort_dir: &str,
    bounds: PageBounds,
) -> Result<(Vec<${STRUCT}>, i64), sqlx::Error> {
    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM ${TABLE} WHERE deleted_at IS NULL AND (\$1::text IS NULL OR name ILIKE \$1)",
    )
    .bind(search)
    .fetch_one(pool)
    .await?;

    let sql = format!(
        "SELECT {COLS} FROM ${TABLE} WHERE deleted_at IS NULL AND (\$1::text IS NULL OR name ILIKE \$1) ORDER BY {sort_col} {sort_dir} LIMIT \$2 OFFSET \$3"
    );
    let items = sqlx::query_as::<_, ${STRUCT}>(&sql)
        .bind(search)
        .bind(bounds.limit)
        .bind(bounds.offset)
        .fetch_all(pool)
        .await?;

    Ok((items, total.0))
}

pub async fn create(pool: &PgPool, id: Uuid, name: &str) -> Result<${STRUCT}, sqlx::Error> {
    let sql = format!("INSERT INTO ${TABLE} (id, name) VALUES (\$1, \$2) RETURNING {COLS}");
    sqlx::query_as::<_, ${STRUCT}>(&sql)
        .bind(id)
        .bind(name)
        .fetch_one(pool)
        .await
}

pub async fn soft_delete(pool: &PgPool, id: Uuid) -> Result<Option<${STRUCT}>, sqlx::Error> {
    base::soft_delete_by_id(pool, "${TABLE}", COLS, id, None).await
}
RUST

cat > "src/services/${MOD}.rs" <<RUST
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::${MOD}::{Create${STRUCT}Request, ${STRUCT}},
    repositories::${MOD} as repo,
    utils::{
        query::{ListQueryParams, PaginationMeta, build_pagination_meta, prepare_list_query},
        validation::validate_dto,
    },
};

const SORT_WHITELIST: &[(&str, &str)] = &[("name", "name"), ("createdAt", "created_at")];

pub async fn list(
    pool: &PgPool,
    params: ListQueryParams,
) -> Result<(Vec<${STRUCT}>, PaginationMeta), AppError> {
    let q = prepare_list_query(&params, SORT_WHITELIST, "created_at");
    let (items, total) =
        repo::find_paginated(pool, q.search.as_deref(), q.sort_col, q.sort_dir, q.bounds).await?;
    Ok((items, build_pagination_meta(q.bounds, total)))
}

pub async fn create(pool: &PgPool, req: Create${STRUCT}Request) -> Result<${STRUCT}, AppError> {
    validate_dto(&req)?;
    Ok(repo::create(pool, Uuid::new_v4(), req.name.trim()).await?)
}

pub async fn soft_delete(pool: &PgPool, id: Uuid) -> Result<${STRUCT}, AppError> {
    repo::soft_delete(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("${STRUCT} '{id}' not found")))
}
RUST

cat > "src/handlers/${MOD}.rs" <<RUST
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::auth::AuthUser,
    models::{
        common::{ApiResponse, PaginatedResponse},
        ${MOD}::{Create${STRUCT}Request, ${STRUCT}},
    },
    services::${MOD} as service,
    state::AppState,
    utils::query::ListQueryParams,
};

pub async fn list(
    State(state): State<AppState>,
    _user: AuthUser,
    Query(query): Query<ListQueryParams>,
) -> Result<Json<PaginatedResponse<${STRUCT}>>, AppError> {
    let (data, meta) = service::list(&state.db, query).await?;
    Ok(Json(PaginatedResponse::ok(data, meta)))
}

pub async fn create(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(payload): Json<Create${STRUCT}Request>,
) -> Result<(StatusCode, Json<ApiResponse<${STRUCT}>>), AppError> {
    let data = service::create(&state.db, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

pub async fn delete(
    State(state): State<AppState>,
    _user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<${STRUCT}>>, AppError> {
    let data = service::soft_delete(&state.db, id).await?;
    Ok(Json(ApiResponse::ok(data)))
}
RUST

cat > "src/routes/${MOD}.rs" <<RUST
use axum::{
    Router,
    routing::{delete, get},
};

use crate::{handlers::${MOD} as handler, state::AppState};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(handler::list).post(handler::create))
        .route("/{id}", delete(handler::delete))
}
RUST

echo "Scaffolded module '${MOD}' (${STRUCT})!"
echo "Next: add 'pub mod ${MOD};' in models/repositories/services/handlers/routes mod.rs and nest '/${TABLE}' in src/routes/mod.rs."
RUST

chmod +x /Users/zaq/rusjak/scripts/new_module.sh
