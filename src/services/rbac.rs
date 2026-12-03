use redis::aio::ConnectionManager;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::rbac::{
        AssignRolePermissionsRequest, AssignUserRolesRequest, CreateMenuRequest,
        CreatePermissionRequest, CreateRoleRequest, MenuItem, Permission, Role,
    },
    repositories::rbac as rbac_repo,
    utils::validation::validate_dto,
};

const RBAC_CACHE_TTL_SECS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedRbac {
    roles: Vec<String>,
    permissions: Vec<String>,
}

fn rbac_cache_key(user_id: Uuid) -> String {
    format!("rbac:access:{user_id}")
}

pub async fn invalidate_user_cache(redis: &Option<ConnectionManager>, user_id: Uuid) {
    let Some(mgr) = redis else { return };
    let mut conn = mgr.clone();
    let _: Result<(), _> = redis::cmd("DEL")
        .arg(rbac_cache_key(user_id))
        .query_async(&mut conn)
        .await;
}

pub async fn get_user_roles_and_permissions(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    user_id: Uuid,
) -> Result<(Vec<String>, Vec<String>), AppError> {
    if let Some(mgr) = redis {
        let mut conn = mgr.clone();
        if let Ok(Some(json_str)) = redis::cmd("GET")
            .arg(rbac_cache_key(user_id))
            .query_async::<Option<String>>(&mut conn)
            .await
            && let Ok(cached) = serde_json::from_str::<CachedRbac>(&json_str)
        {
            return Ok((cached.roles, cached.permissions));
        }
    }

    let roles = rbac_repo::get_user_role_slugs(pool, user_id).await?;
    let permissions = rbac_repo::get_user_permission_codes(pool, user_id).await?;

    if let Some(mgr) = redis
        && let Ok(payload) = serde_json::to_string(&CachedRbac {
            roles: roles.clone(),
            permissions: permissions.clone(),
        })
    {
        let mut conn = mgr.clone();
        let _: Result<(), _> = redis::cmd("SET")
            .arg(rbac_cache_key(user_id))
            .arg(payload)
            .arg("EX")
            .arg(RBAC_CACHE_TTL_SECS)
            .query_async(&mut conn)
            .await;
    }

    Ok((roles, permissions))
}

/// Checks if a user has `required_permission` (or `admin` role). Returns `403 Forbidden` if not.
pub async fn authorize(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    user_id: Uuid,
    required_permission: &str,
) -> Result<(), AppError> {
    let (roles, permissions) = get_user_roles_and_permissions(pool, redis, user_id).await?;
    if can_access(&roles, &permissions, required_permission) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "Missing required permission: {required_permission}"
        )))
    }
}

/// Pure helper for checking permission membership (`admin` bypasses all permission checks).
pub fn can_access(roles: &[String], permissions: &[String], required: &str) -> bool {
    roles.iter().any(|r| r == "admin") || permissions.iter().any(|p| p == required)
}

pub async fn get_my_menus(pool: &PgPool, user_id: Uuid) -> Result<Vec<MenuItem>, AppError> {
    Ok(rbac_repo::get_accessible_menus(pool, user_id).await?)
}

pub async fn list_roles(pool: &PgPool) -> Result<Vec<Role>, AppError> {
    Ok(rbac_repo::list_roles(pool).await?)
}

pub async fn create_role(pool: &PgPool, req: CreateRoleRequest) -> Result<Role, AppError> {
    validate_dto(&req)?;
    let slug = req.slug.trim().to_lowercase();
    let name = req.name.trim();
    Ok(rbac_repo::create_role(pool, Uuid::new_v4(), &slug, name, req.description.trim()).await?)
}

pub async fn list_permissions(pool: &PgPool) -> Result<Vec<Permission>, AppError> {
    Ok(rbac_repo::list_permissions(pool).await?)
}

pub async fn create_permission(
    pool: &PgPool,
    req: CreatePermissionRequest,
) -> Result<Permission, AppError> {
    validate_dto(&req)?;
    let code = req.code.trim().to_lowercase();
    Ok(rbac_repo::create_permission(pool, Uuid::new_v4(), &code, req.description.trim()).await?)
}

pub async fn create_menu(pool: &PgPool, req: CreateMenuRequest) -> Result<MenuItem, AppError> {
    validate_dto(&req)?;
    Ok(rbac_repo::create_menu(
        pool,
        Uuid::new_v4(),
        req.parent_id,
        req.code.trim(),
        req.label.trim(),
        req.path.trim(),
        req.icon.trim(),
        req.sort_order,
        req.permission_code.as_deref().map(str::trim),
    )
    .await?)
}

pub async fn assign_role_permissions(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    role_id: Uuid,
    req: AssignRolePermissionsRequest,
) -> Result<(), AppError> {
    let affected_users =
        rbac_repo::replace_role_permissions(pool, role_id, &req.permission_ids).await?;
    for uid in affected_users {
        invalidate_user_cache(redis, uid).await;
    }
    Ok(())
}

pub async fn assign_user_roles(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    user_id: Uuid,
    req: AssignUserRolesRequest,
) -> Result<(), AppError> {
    rbac_repo::replace_user_roles(pool, user_id, &req.role_ids).await?;
    invalidate_user_cache(redis, user_id).await;
    Ok(())
}
