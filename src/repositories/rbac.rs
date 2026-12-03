use sqlx::PgPool;
use uuid::Uuid;

use crate::models::rbac::{MenuItem, Permission, Role};

pub async fn get_user_role_slugs(pool: &PgPool, user_id: Uuid) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT r.slug
        FROM roles r
        JOIN user_roles ur ON ur.role_id = r.id
        WHERE ur.user_id = $1
        ORDER BY r.slug ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|(s,)| s).collect())
}

pub async fn get_user_permission_codes(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT DISTINCT p.code
        FROM permissions p
        JOIN role_permissions rp ON rp.permission_id = p.id
        JOIN user_roles ur ON ur.role_id = rp.role_id
        WHERE ur.user_id = $1
        ORDER BY p.code ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|(c,)| c).collect())
}

pub async fn get_accessible_menus(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<MenuItem>, sqlx::Error> {
    sqlx::query_as::<_, MenuItem>(
        r#"
        SELECT DISTINCT m.id, m.parent_id, m.code, m.label, m.path, m.icon, m.sort_order, m.permission_code
        FROM menus m
        WHERE m.permission_code IS NULL
           OR m.permission_code IN (
                SELECT p.code
                FROM permissions p
                JOIN role_permissions rp ON rp.permission_id = p.id
                JOIN user_roles ur ON ur.role_id = rp.role_id
                WHERE ur.user_id = $1
           )
           OR EXISTS (
                SELECT 1
                FROM roles r
                JOIN user_roles ur ON ur.role_id = r.id
                WHERE ur.user_id = $1 AND r.slug = 'admin'
           )
        ORDER BY m.sort_order ASC, m.label ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
}

pub async fn list_roles(pool: &PgPool) -> Result<Vec<Role>, sqlx::Error> {
    sqlx::query_as::<_, Role>(
        "SELECT id, slug, name, description, created_at FROM roles ORDER BY slug ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn create_role(
    pool: &PgPool,
    id: Uuid,
    slug: &str,
    name: &str,
    description: &str,
) -> Result<Role, sqlx::Error> {
    sqlx::query_as::<_, Role>(
        r#"
        INSERT INTO roles (id, slug, name, description)
        VALUES ($1, $2, $3, $4)
        RETURNING id, slug, name, description, created_at
        "#,
    )
    .bind(id)
    .bind(slug)
    .bind(name)
    .bind(description)
    .fetch_one(pool)
    .await
}

pub async fn list_permissions(pool: &PgPool) -> Result<Vec<Permission>, sqlx::Error> {
    sqlx::query_as::<_, Permission>(
        "SELECT id, code, description, created_at FROM permissions ORDER BY code ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn create_permission(
    pool: &PgPool,
    id: Uuid,
    code: &str,
    description: &str,
) -> Result<Permission, sqlx::Error> {
    sqlx::query_as::<_, Permission>(
        r#"
        INSERT INTO permissions (id, code, description)
        VALUES ($1, $2, $3)
        RETURNING id, code, description, created_at
        "#,
    )
    .bind(id)
    .bind(code)
    .bind(description)
    .fetch_one(pool)
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn create_menu(
    pool: &PgPool,
    id: Uuid,
    parent_id: Option<Uuid>,
    code: &str,
    label: &str,
    path: &str,
    icon: &str,
    sort_order: i32,
    permission_code: Option<&str>,
) -> Result<MenuItem, sqlx::Error> {
    sqlx::query_as::<_, MenuItem>(
        r#"
        INSERT INTO menus (id, parent_id, code, label, path, icon, sort_order, permission_code)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, parent_id, code, label, path, icon, sort_order, permission_code
        "#,
    )
    .bind(id)
    .bind(parent_id)
    .bind(code)
    .bind(label)
    .bind(path)
    .bind(icon)
    .bind(sort_order)
    .bind(permission_code)
    .fetch_one(pool)
    .await
}

pub async fn replace_role_permissions(
    pool: &PgPool,
    role_id: Uuid,
    permission_ids: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM role_permissions WHERE role_id = $1")
        .bind(role_id)
        .execute(&mut *tx)
        .await?;

    for perm_id in permission_ids {
        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(role_id)
        .bind(perm_id)
        .execute(&mut *tx)
        .await?;
    }

    let affected_users: Vec<(Uuid,)> =
        sqlx::query_as("SELECT user_id FROM user_roles WHERE role_id = $1")
            .bind(role_id)
            .fetch_all(&mut *tx)
            .await?;

    tx.commit().await?;
    Ok(affected_users.into_iter().map(|(id,)| id).collect())
}

pub async fn replace_user_roles(
    pool: &PgPool,
    user_id: Uuid,
    role_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM user_roles WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

    for role_id in role_ids {
        sqlx::query(
            "INSERT INTO user_roles (user_id, role_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(role_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await
}

pub async fn assign_default_role(pool: &PgPool, user_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO user_roles (user_id, role_id)
        SELECT $1, id FROM roles WHERE slug = 'user'
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}
