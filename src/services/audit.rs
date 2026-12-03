use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::system::AuditLog,
    utils::query::{ListQueryParams, PaginationMeta, build_pagination_meta, prepare_list_query},
};

const AUDIT_SORT_WHITELIST: &[(&str, &str)] = &[
    ("action", "action"),
    ("entity", "entity"),
    ("createdAt", "created_at"),
];

/// Records an audit log asynchronously without blocking the HTTP response.
pub fn record(
    pool: PgPool,
    user_id: Option<Uuid>,
    action: &'static str,
    entity: &'static str,
    entity_id: Option<String>,
    metadata: Value,
) {
    tokio::spawn(async move {
        let res = sqlx::query(
            r#"
            INSERT INTO audit_logs (id, user_id, action, entity, entity_id, metadata)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(action)
        .bind(entity)
        .bind(entity_id)
        .bind(metadata)
        .execute(&pool)
        .await;

        if let Err(err) = res {
            tracing::warn!(error = %err, action, entity, "failed to write audit log");
        }
    });
}

pub async fn list_audit_logs(
    pool: &PgPool,
    params: ListQueryParams,
) -> Result<(Vec<AuditLog>, PaginationMeta), AppError> {
    let q = prepare_list_query(&params, AUDIT_SORT_WHITELIST, "created_at");

    let total: (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM audit_logs
        WHERE ($1::text IS NULL OR action ILIKE $1 OR entity ILIKE $1)
        "#,
    )
    .bind(q.search.as_deref())
    .fetch_one(pool)
    .await?;

    let sql = format!(
        r#"
        SELECT id, user_id, action, entity, entity_id, metadata, created_at
        FROM audit_logs
        WHERE ($1::text IS NULL OR action ILIKE $1 OR entity ILIKE $1)
        ORDER BY {} {}
        LIMIT $2 OFFSET $3
        "#,
        q.sort_col, q.sort_dir
    );

    let items = sqlx::query_as::<_, AuditLog>(&sql)
        .bind(q.search.as_deref())
        .bind(q.bounds.limit)
        .bind(q.bounds.offset)
        .fetch_all(pool)
        .await?;

    let meta = build_pagination_meta(q.bounds, total.0);
    Ok((items, meta))
}
