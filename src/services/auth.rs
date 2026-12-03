use std::sync::Arc;

use dashmap::DashMap;
use redis::aio::ConnectionManager;
use secrecy::ExposeSecret;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    config::AppConfig,
    error::AppError,
    models::auth::{AuthData, LoginRequest, MeData, RefreshTokenRequest, RegisterRequest},
    repositories::{rbac as rbac_repo, user as user_repo},
    services::rbac as rbac_service,
    utils::{cache, jwt, password, validation::validate_dto},
};

const REFRESH_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;
const MAX_LOGIN_ATTEMPTS: u32 = 5;
const LOGIN_LOCKOUT_SECS: u64 = 300; // 5 minutes

fn refresh_key(token: &str) -> String {
    format!("refresh:{token}")
}

async fn store_refresh_token(
    redis: &Option<ConnectionManager>,
    token: &str,
    user_id: Uuid,
) -> Result<(), AppError> {
    let Some(mgr) = redis else {
        return Ok(());
    };
    let mut conn = mgr.clone();
    redis::cmd("SET")
        .arg(refresh_key(token))
        .arg(user_id.to_string())
        .arg("EX")
        .arg(REFRESH_TTL_SECONDS)
        .query_async::<()>(&mut conn)
        .await
        .map_err(|e| AppError::Internal(format!("Redis error storing refresh token: {e}")))
}

async fn issue_auth_data(
    redis: &Option<ConnectionManager>,
    config: &AppConfig,
    user: crate::models::auth::User,
) -> Result<AuthData, AppError> {
    let access_token = jwt::sign_token(
        user.id,
        &user.email,
        &user.role,
        config.jwt_secret.expose_secret(),
        config.jwt_expires_in_hours,
    )?;
    let refresh_token = Uuid::new_v4().to_string();
    store_refresh_token(redis, &refresh_token, user.id).await?;

    Ok(AuthData {
        access_token,
        refresh_token,
        token_type: "Bearer",
        user,
    })
}

pub async fn register(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    config: &AppConfig,
    req: RegisterRequest,
) -> Result<AuthData, AppError> {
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
    issue_auth_data(redis, config, user).await
}

pub async fn login(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    config: &AppConfig,
    req: LoginRequest,
) -> Result<AuthData, AppError> {
    validate_dto(&req)?;
    let email = req.email.trim().to_lowercase();
    let fail_key = format!("login_fail:{email}");

    let attempts = cache::get_json::<u32>(redis, fallback, &fail_key)
        .await
        .unwrap_or(0);
    if attempts >= MAX_LOGIN_ATTEMPTS {
        return Err(AppError::TooManyRequests(
            "Too many failed login attempts. Try again in 5 minutes".to_string(),
        ));
    }

    let Some(user) = user_repo::find_by_email(pool, &email).await? else {
        cache::set_json_ex(
            redis,
            fallback,
            &fail_key,
            &(attempts + 1),
            LOGIN_LOCKOUT_SECS,
        )
        .await;
        return Err(AppError::Unauthorized(
            "Invalid email or password".to_string(),
        ));
    };

    let valid = password::verify_password(&req.password, &user.password_hash)?;
    if !valid {
        cache::set_json_ex(
            redis,
            fallback,
            &fail_key,
            &(attempts + 1),
            LOGIN_LOCKOUT_SECS,
        )
        .await;
        return Err(AppError::Unauthorized(
            "Invalid email or password".to_string(),
        ));
    }

    cache::del(redis, fallback, &fail_key).await;
    issue_auth_data(redis, config, user).await
}

pub async fn get_me(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    user_id: Uuid,
) -> Result<MeData, AppError> {
    let user = user_repo::find_by_id(pool, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;
    let (roles, permissions) =
        rbac_service::get_user_roles_and_permissions(pool, redis, user_id).await?;
    let menus = rbac_service::get_my_menus(pool, user_id).await?;

    Ok(MeData {
        user,
        roles,
        permissions,
        menus,
    })
}

pub async fn refresh(
    pool: &PgPool,
    redis: &Option<ConnectionManager>,
    config: &AppConfig,
    req: RefreshTokenRequest,
) -> Result<AuthData, AppError> {
    validate_dto(&req)?;
    let mgr = redis
        .as_ref()
        .ok_or_else(|| AppError::Internal("Redis is required for refresh tokens".to_string()))?;

    let mut conn = mgr.clone();
    let key = refresh_key(req.refresh_token.trim());
    let stored_user_id: Option<String> =
        redis::cmd("GET")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .map_err(|e| AppError::Internal(format!("Redis error reading refresh token: {e}")))?;

    let user_id_str = stored_user_id
        .ok_or_else(|| AppError::Unauthorized("Invalid or expired refresh token".to_string()))?;

    // Rotate token: delete old refresh token immediately
    let _: () = redis::cmd("DEL")
        .arg(&key)
        .query_async(&mut conn)
        .await
        .map_err(|e| AppError::Internal(format!("Redis error deleting refresh token: {e}")))?;

    let user_id = Uuid::parse_str(&user_id_str)
        .map_err(|_| AppError::Unauthorized("Invalid refresh token payload".to_string()))?;
    let user = user_repo::find_by_id(pool, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

    issue_auth_data(redis, config, user).await
}

pub async fn logout(
    redis: &Option<ConnectionManager>,
    req: RefreshTokenRequest,
) -> Result<(), AppError> {
    validate_dto(&req)?;
    let Some(mgr) = redis else {
        return Ok(());
    };
    let mut conn = mgr.clone();
    let _: () = redis::cmd("DEL")
        .arg(refresh_key(req.refresh_token.trim()))
        .query_async(&mut conn)
        .await
        .map_err(|e| AppError::Internal(format!("Redis error revoking refresh token: {e}")))?;
    Ok(())
}
