use sqlx::{FromRow, PgPool, postgres::PgRow};
use uuid::Uuid;

/// Reusable soft-delete & bulk-action repository helpers.
/// `table` and `returning_cols` must always be compile-time `&'static str` constants.
pub async fn soft_delete_by_id<T>(
    pool: &PgPool,
    table: &'static str,
    returning_cols: &'static str,
    id: Uuid,
    user_id: Option<Uuid>,
) -> Result<Option<T>, sqlx::Error>
where
    T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
{
    match user_id {
        Some(uid) => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NOW(), updated_at = NOW() WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL RETURNING {returning_cols}"
            );
            sqlx::query_as::<_, T>(&sql)
                .bind(id)
                .bind(uid)
                .fetch_optional(pool)
                .await
        }
        None => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NOW(), updated_at = NOW() WHERE id = $1 AND deleted_at IS NULL RETURNING {returning_cols}"
            );
            sqlx::query_as::<_, T>(&sql)
                .bind(id)
                .fetch_optional(pool)
                .await
        }
    }
}

pub async fn restore_by_id<T>(
    pool: &PgPool,
    table: &'static str,
    returning_cols: &'static str,
    id: Uuid,
    user_id: Option<Uuid>,
) -> Result<Option<T>, sqlx::Error>
where
    T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
{
    match user_id {
        Some(uid) => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NULL, updated_at = NOW() WHERE id = $1 AND user_id = $2 AND deleted_at IS NOT NULL RETURNING {returning_cols}"
            );
            sqlx::query_as::<_, T>(&sql)
                .bind(id)
                .bind(uid)
                .fetch_optional(pool)
                .await
        }
        None => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NULL, updated_at = NOW() WHERE id = $1 AND deleted_at IS NOT NULL RETURNING {returning_cols}"
            );
            sqlx::query_as::<_, T>(&sql)
                .bind(id)
                .fetch_optional(pool)
                .await
        }
    }
}

pub async fn bulk_soft_delete(
    pool: &PgPool,
    table: &'static str,
    ids: &[Uuid],
    user_id: Option<Uuid>,
) -> Result<u64, sqlx::Error> {
    let res = match user_id {
        Some(uid) => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NOW(), updated_at = NOW() WHERE user_id = $1 AND id = ANY($2) AND deleted_at IS NULL"
            );
            sqlx::query(&sql).bind(uid).bind(ids).execute(pool).await?
        }
        None => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NOW(), updated_at = NOW() WHERE id = ANY($1) AND deleted_at IS NULL"
            );
            sqlx::query(&sql).bind(ids).execute(pool).await?
        }
    };
    Ok(res.rows_affected())
}

pub async fn bulk_restore(
    pool: &PgPool,
    table: &'static str,
    ids: &[Uuid],
    user_id: Option<Uuid>,
) -> Result<u64, sqlx::Error> {
    let res = match user_id {
        Some(uid) => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NULL, updated_at = NOW() WHERE user_id = $1 AND id = ANY($2) AND deleted_at IS NOT NULL"
            );
            sqlx::query(&sql).bind(uid).bind(ids).execute(pool).await?
        }
        None => {
            let sql = format!(
                "UPDATE {table} SET deleted_at = NULL, updated_at = NOW() WHERE id = ANY($1) AND deleted_at IS NOT NULL"
            );
            sqlx::query(&sql).bind(ids).execute(pool).await?
        }
    };
    Ok(res.rows_affected())
}
