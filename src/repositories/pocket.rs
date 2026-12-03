use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    models::pocket::{BulkActionType, Pocket},
    repositories::base,
    utils::query::PageBounds,
};

const POCKET_COLS: &str = "id, user_id, name, balance, created_at, updated_at, deleted_at";

pub async fn find_paginated_by_user(
    pool: &PgPool,
    user_id: Uuid,
    search_pattern: Option<&str>,
    sort_col: &str,
    sort_dir: &str,
    bounds: PageBounds,
) -> Result<(Vec<Pocket>, i64), sqlx::Error> {
    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM pockets
        WHERE user_id = $1
          AND deleted_at IS NULL
          AND ($2::text IS NULL OR name ILIKE $2)
        "#,
    )
    .bind(user_id)
    .bind(search_pattern)
    .fetch_one(pool)
    .await?;

    // `sort_col` and `sort_dir` are strictly whitelisted by `utils::query::resolve_sort`.
    let sql = format!(
        r#"
        SELECT id, user_id, name, balance, created_at, updated_at, deleted_at
        FROM pockets
        WHERE user_id = $1
          AND deleted_at IS NULL
          AND ($2::text IS NULL OR name ILIKE $2)
        ORDER BY {sort_col} {sort_dir}
        LIMIT $3 OFFSET $4
        "#
    );

    let items = sqlx::query_as::<_, Pocket>(&sql)
        .bind(user_id)
        .bind(search_pattern)
        .bind(bounds.limit)
        .bind(bounds.offset)
        .fetch_all(pool)
        .await?;

    Ok((items, total.0))
}

pub async fn find_all_active_for_export(
    pool: &PgPool,
    user_id: Uuid,
    search_pattern: Option<&str>,
    limit: i64,
) -> Result<Vec<Pocket>, sqlx::Error> {
    sqlx::query_as::<_, Pocket>(
        r#"
        SELECT id, user_id, name, balance, created_at, updated_at, deleted_at
        FROM pockets
        WHERE user_id = $1
          AND deleted_at IS NULL
          AND ($2::text IS NULL OR name ILIKE $2)
        ORDER BY created_at ASC
        LIMIT $3
        "#,
    )
    .bind(user_id)
    .bind(search_pattern)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn find_by_id_and_user(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
) -> Result<Option<Pocket>, sqlx::Error> {
    sqlx::query_as::<_, Pocket>(
        "SELECT id, user_id, name, balance, created_at, updated_at, deleted_at FROM pockets WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
}

pub async fn create(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
    name: &str,
    balance: i64,
) -> Result<Pocket, sqlx::Error> {
    sqlx::query_as::<_, Pocket>(
        r#"
        INSERT INTO pockets (id, user_id, name, balance)
        VALUES ($1, $2, $3, $4)
        RETURNING id, user_id, name, balance, created_at, updated_at, deleted_at
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(balance)
    .fetch_one(pool)
    .await
}

pub async fn bulk_create(
    pool: &PgPool,
    user_id: Uuid,
    rows: &[(String, i64)],
) -> Result<Vec<Pocket>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let mut created = Vec::with_capacity(rows.len());

    for (name, balance) in rows {
        let pocket = sqlx::query_as::<_, Pocket>(
            r#"
            INSERT INTO pockets (id, user_id, name, balance)
            VALUES ($1, $2, $3, $4)
            RETURNING id, user_id, name, balance, created_at, updated_at, deleted_at
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(name)
        .bind(balance)
        .fetch_one(&mut *tx)
        .await?;
        created.push(pocket);
    }

    tx.commit().await?;
    Ok(created)
}

/// Atomically debits an active pocket only if balance >= amount.
pub async fn debit_atomic(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
    amount: i64,
) -> Result<Option<Pocket>, sqlx::Error> {
    sqlx::query_as::<_, Pocket>(
        r#"
        UPDATE pockets
        SET balance = balance - $3, updated_at = NOW()
        WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL AND balance >= $3
        RETURNING id, user_id, name, balance, created_at, updated_at, deleted_at
        "#,
    )
    .bind(id)
    .bind(user_id)
    .bind(amount)
    .fetch_optional(pool)
    .await
}

pub async fn soft_delete(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
) -> Result<Option<Pocket>, sqlx::Error> {
    base::soft_delete_by_id(pool, "pockets", POCKET_COLS, id, Some(user_id)).await
}

pub async fn restore(
    pool: &PgPool,
    id: Uuid,
    user_id: Uuid,
) -> Result<Option<Pocket>, sqlx::Error> {
    base::restore_by_id(pool, "pockets", POCKET_COLS, id, Some(user_id)).await
}

/// Executes selected-row multi-action in a single atomic transaction.
pub async fn bulk_action(
    pool: &PgPool,
    user_id: Uuid,
    ids: &[Uuid],
    action: BulkActionType,
    amount: Option<i64>,
) -> Result<u64, sqlx::Error> {
    match action {
        BulkActionType::Delete => base::bulk_soft_delete(pool, "pockets", ids, Some(user_id)).await,
        BulkActionType::Restore => base::bulk_restore(pool, "pockets", ids, Some(user_id)).await,
        BulkActionType::Credit => {
            let res = sqlx::query(
                "UPDATE pockets SET balance = balance + $3, updated_at = NOW() WHERE user_id = $1 AND id = ANY($2) AND deleted_at IS NULL",
            )
            .bind(user_id)
            .bind(ids)
            .bind(amount.unwrap_or(0))
            .execute(pool)
            .await?;
            Ok(res.rows_affected())
        }
        BulkActionType::Debit => {
            let res = sqlx::query(
                "UPDATE pockets SET balance = balance - $3, updated_at = NOW() WHERE user_id = $1 AND id = ANY($2) AND deleted_at IS NULL AND balance >= $3",
            )
            .bind(user_id)
            .bind(ids)
            .bind(amount.unwrap_or(0))
            .execute(pool)
            .await?;
            Ok(res.rows_affected())
        }
    }
}
