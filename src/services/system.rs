use chrono::Utc;
use redis::aio::ConnectionManager;
use sqlx::PgPool;

use crate::{
    error::AppError,
    models::system::{
        BackupMenu, BackupPermission, BackupPocket, BackupRole, BackupRolePermission,
        BackupSnapshot, BackupUser, BackupUserRole, RestoreSummary,
    },
    services::rbac as rbac_service,
};

pub async fn export_backup(pool: &PgPool) -> Result<BackupSnapshot, AppError> {
    let roles = sqlx::query_as::<_, BackupRole>(
        "SELECT id, slug, name, description, created_at FROM roles ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;

    let permissions = sqlx::query_as::<_, BackupPermission>(
        "SELECT id, code, description, created_at FROM permissions ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;

    let menus = sqlx::query_as::<_, BackupMenu>(
        "SELECT id, parent_id, code, label, path, icon, sort_order, permission_code, created_at FROM menus ORDER BY sort_order ASC",
    )
    .fetch_all(pool)
    .await?;

    let role_permissions = sqlx::query_as::<_, BackupRolePermission>(
        "SELECT role_id, permission_id FROM role_permissions",
    )
    .fetch_all(pool)
    .await?;

    let users = sqlx::query_as::<_, BackupUser>(
        "SELECT id, name, email, role, password_hash, created_at, updated_at, deleted_at FROM users ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;

    let user_roles = sqlx::query_as::<_, BackupUserRole>("SELECT user_id, role_id FROM user_roles")
        .fetch_all(pool)
        .await?;

    let pockets = sqlx::query_as::<_, BackupPocket>(
        "SELECT id, user_id, name, balance, created_at, updated_at, deleted_at FROM pockets ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(BackupSnapshot {
        version: "1.0".to_string(),
        exported_at: Utc::now(),
        roles,
        permissions,
        menus,
        role_permissions,
        users,
        user_roles,
        pockets,
    })
}

/// Restores a JSON backup snapshot inside a single atomic transaction (upsert-safe).
pub async fn restore_backup(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    snapshot: BackupSnapshot,
) -> Result<RestoreSummary, AppError> {
    let mut tx = pool.begin().await?;

    for r in &snapshot.roles {
        sqlx::query(
            r#"
            INSERT INTO roles (id, slug, name, description, created_at)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (id) DO UPDATE SET slug = EXCLUDED.slug, name = EXCLUDED.name, description = EXCLUDED.description
            "#,
        )
        .bind(r.id)
        .bind(&r.slug)
        .bind(&r.name)
        .bind(&r.description)
        .bind(r.created_at)
        .execute(&mut *tx)
        .await?;
    }

    for p in &snapshot.permissions {
        sqlx::query(
            r#"
            INSERT INTO permissions (id, code, description, created_at)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, description = EXCLUDED.description
            "#,
        )
        .bind(p.id)
        .bind(&p.code)
        .bind(&p.description)
        .bind(p.created_at)
        .execute(&mut *tx)
        .await?;
    }

    for m in &snapshot.menus {
        sqlx::query(
            r#"
            INSERT INTO menus (id, parent_id, code, label, path, icon, sort_order, permission_code, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT (id) DO UPDATE SET label = EXCLUDED.label, path = EXCLUDED.path, icon = EXCLUDED.icon, sort_order = EXCLUDED.sort_order, permission_code = EXCLUDED.permission_code
            "#,
        )
        .bind(m.id)
        .bind(m.parent_id)
        .bind(&m.code)
        .bind(&m.label)
        .bind(&m.path)
        .bind(&m.icon)
        .bind(m.sort_order)
        .bind(&m.permission_code)
        .bind(m.created_at)
        .execute(&mut *tx)
        .await?;
    }

    for rp in &snapshot.role_permissions {
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(rp.role_id)
        .bind(rp.permission_id)
        .execute(&mut *tx)
        .await?;
    }

    for u in &snapshot.users {
        sqlx::query(
            r#"
            INSERT INTO users (id, name, email, role, password_hash, created_at, updated_at, deleted_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, email = EXCLUDED.email, role = EXCLUDED.role, updated_at = EXCLUDED.updated_at, deleted_at = EXCLUDED.deleted_at
            "#,
        )
        .bind(u.id)
        .bind(&u.name)
        .bind(&u.email)
        .bind(&u.role)
        .bind(&u.password_hash)
        .bind(u.created_at)
        .bind(u.updated_at)
        .bind(u.deleted_at)
        .execute(&mut *tx)
        .await?;
    }

    for ur in &snapshot.user_roles {
        sqlx::query(
            "INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(ur.user_id)
        .bind(ur.role_id)
        .execute(&mut *tx)
        .await?;
    }

    for pk in &snapshot.pockets {
        sqlx::query(
            r#"
            INSERT INTO pockets (id, user_id, name, balance, created_at, updated_at, deleted_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, balance = EXCLUDED.balance, updated_at = EXCLUDED.updated_at, deleted_at = EXCLUDED.deleted_at
            "#,
        )
        .bind(pk.id)
        .bind(pk.user_id)
        .bind(&pk.name)
        .bind(pk.balance)
        .bind(pk.created_at)
        .bind(pk.updated_at)
        .bind(pk.deleted_at)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    for u in &snapshot.users {
        rbac_service::invalidate_user_cache(redis, u.id).await;
    }

    Ok(RestoreSummary {
        roles: snapshot.roles.len(),
        permissions: snapshot.permissions.len(),
        menus: snapshot.menus.len(),
        users: snapshot.users.len(),
        pockets: snapshot.pockets.len(),
    })
}
