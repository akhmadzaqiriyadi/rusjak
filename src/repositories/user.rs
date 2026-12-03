use sqlx::PgPool;
use uuid::Uuid;

use crate::{models::auth::User, repositories::base, utils::query::PageBounds};

const USER_COLS: &str = "id, name, email, role, password_hash, created_at, updated_at, deleted_at";

pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        "SELECT id, name, email, role, password_hash, created_at, updated_at, deleted_at FROM users WHERE email = $1 AND deleted_at IS NULL",
    )
    .bind(email)
    .fetch_optional(pool)
    .await
}

pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        "SELECT id, name, email, role, password_hash, created_at, updated_at, deleted_at FROM users WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn find_paginated(
    pool: &PgPool,
    search_pattern: Option<&str>,
    sort_col: &str,
    sort_dir: &str,
    bounds: PageBounds,
) -> Result<(Vec<User>, i64), sqlx::Error> {
    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM users
        WHERE deleted_at IS NULL
          AND ($1::text IS NULL OR name ILIKE $1 OR email ILIKE $1)
        "#,
    )
    .bind(search_pattern)
    .fetch_one(pool)
    .await?;

    let sql = format!(
        r#"
        SELECT id, name, email, role, password_hash, created_at, updated_at, deleted_at
        FROM users
        WHERE deleted_at IS NULL
          AND ($1::text IS NULL OR name ILIKE $1 OR email ILIKE $1)
        ORDER BY {sort_col} {sort_dir}
        LIMIT $2 OFFSET $3
        "#
    );

    let items = sqlx::query_as::<_, User>(&sql)
        .bind(search_pattern)
        .bind(bounds.limit)
        .bind(bounds.offset)
        .fetch_all(pool)
        .await?;

    Ok((items, total.0))
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    name: &str,
    email: &str,
    password_hash: &str,
) -> Result<User, sqlx::Error> {
    sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (id, name, email, role, password_hash)
        VALUES ($1, $2, $3, 'user', $4)
        RETURNING id, name, email, role, password_hash, created_at, updated_at, deleted_at
        "#,
    )
    .bind(id)
    .bind(name)
    .bind(email)
    .bind(password_hash)
    .fetch_one(pool)
    .await
}

pub async fn update_profile(
    pool: &PgPool,
    id: Uuid,
    name: Option<&str>,
    email: Option<&str>,
) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        r#"
        UPDATE users
        SET name = COALESCE($2, name),
            email = COALESCE($3, email),
            updated_at = NOW()
        WHERE id = $1 AND deleted_at IS NULL
        RETURNING id, name, email, role, password_hash, created_at, updated_at, deleted_at
        "#,
    )
    .bind(id)
    .bind(name)
    .bind(email)
    .fetch_optional(pool)
    .await
}

pub async fn soft_delete(pool: &PgPool, id: Uuid) -> Result<Option<User>, sqlx::Error> {
    base::soft_delete_by_id(pool, "users", USER_COLS, id, None).await
}

pub async fn restore(pool: &PgPool, id: Uuid) -> Result<Option<User>, sqlx::Error> {
    base::restore_by_id(pool, "users", USER_COLS, id, None).await
}

pub async fn bulk_soft_delete(pool: &PgPool, ids: &[Uuid]) -> Result<u64, sqlx::Error> {
    base::bulk_soft_delete(pool, "users", ids, None).await
}

pub async fn bulk_restore(pool: &PgPool, ids: &[Uuid]) -> Result<u64, sqlx::Error> {
    base::bulk_restore(pool, "users", ids, None).await
}
