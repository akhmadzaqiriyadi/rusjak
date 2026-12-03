use std::sync::Arc;

use dashmap::DashMap;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        auth::{RegisterRequest, UpdateUserRequest, User},
        pocket::{BulkActionRequest, BulkActionType},
    },
    repositories::{rbac as rbac_repo, user as user_repo},
    utils::{
        cache, password,
        query::{ListQueryParams, PaginationMeta, build_pagination_meta, prepare_list_query},
        validation::validate_dto,
    },
};

const USER_SORT_WHITELIST: &[(&str, &str)] = &[
    ("name", "name"),
    ("email", "email"),
    ("role", "role"),
    ("createdAt", "created_at"),
];

pub async fn list_users(
    pool: &PgPool,
    params: ListQueryParams,
) -> Result<(Vec<User>, PaginationMeta), AppError> {
    let q = prepare_list_query(&params, USER_SORT_WHITELIST, "created_at");

    let (items, total) =
        user_repo::find_paginated(pool, q.search.as_deref(), q.sort_col, q.sort_dir, q.bounds)
            .await?;
    let meta = build_pagination_meta(q.bounds, total);
    Ok((items, meta))
}

pub async fn get_user(pool: &PgPool, id: Uuid) -> Result<User, AppError> {
    user_repo::find_by_id(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("User '{id}' not found")))
}

pub async fn create_user(pool: &PgPool, req: RegisterRequest) -> Result<User, AppError> {
    validate_dto(&req)?;
    let email = req.email.trim().to_lowercase();
    let name = req.name.trim();

    if user_repo::find_by_email(pool, &email).await?.is_some() {
        return Err(AppError::Conflict(
            "Email is already registered".to_string(),
        ));
    }

    let password_hash = password::hash_password(&req.password)?;
    let user = user_repo::create(pool, Uuid::new_v4(), name, &email, &password_hash).await?;
    rbac_repo::assign_default_role(pool, user.id).await?;
    Ok(user)
}

pub async fn update_user(
    pool: &PgPool,
    id: Uuid,
    req: UpdateUserRequest,
) -> Result<User, AppError> {
    validate_dto(&req)?;
    let name = req.name.as_deref().map(str::trim);
    let email = req.email.as_deref().map(|e| e.trim().to_lowercase());

    user_repo::update_profile(pool, id, name, email.as_deref())
        .await?
        .ok_or_else(|| AppError::NotFound(format!("User '{id}' not found")))
}

pub async fn soft_delete_user(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    id: Uuid,
) -> Result<User, AppError> {
    let deleted = user_repo::soft_delete(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("User '{id}' not found")))?;
    cache::set_json_ex(redis, fallback, &format!("revoked:{id}"), &true, 86_400).await;
    Ok(deleted)
}

pub async fn restore_user(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    id: Uuid,
) -> Result<User, AppError> {
    let restored = user_repo::restore(pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Deleted user '{id}' not found")))?;
    cache::del(redis, fallback, &format!("revoked:{id}")).await;
    Ok(restored)
}

pub async fn bulk_action_users(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    req: BulkActionRequest,
) -> Result<u64, AppError> {
    validate_dto(&req)?;
    match req.action {
        BulkActionType::Delete => {
            let affected = user_repo::bulk_soft_delete(pool, &req.ids).await?;
            for id in &req.ids {
                cache::set_json_ex(redis, fallback, &format!("revoked:{id}"), &true, 86_400).await;
            }
            Ok(affected)
        }
        BulkActionType::Restore => {
            let affected = user_repo::bulk_restore(pool, &req.ids).await?;
            for id in &req.ids {
                cache::del(redis, fallback, &format!("revoked:{id}")).await;
            }
            Ok(affected)
        }
        BulkActionType::Credit | BulkActionType::Debit => Err(AppError::BadRequest(
            "Only 'delete' and 'restore' are supported for users".to_string(),
        )),
    }
}
