use axum::{extract::FromRequestParts, http::request::Parts};
use secrecy::ExposeSecret;
use uuid::Uuid;

use crate::{
    error::AppError,
    state::AppState,
    utils::{cache, jwt},
};

/// Extractor that authenticates `Authorization: Bearer <token>` on protected routes.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    #[allow(dead_code)]
    pub email: String,
    #[allow(dead_code)]
    pub role: String,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("Missing Authorization header".to_string()))?;

        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| AppError::Unauthorized("Invalid Authorization scheme".to_string()))?;

        let claims = jwt::verify_token(token, state.config.jwt_secret.expose_secret())?;

        let revoked_key = format!("revoked:{}", claims.sub);
        if cache::get_json::<bool>(&state.redis, &state.cache, &revoked_key)
            .await
            .unwrap_or(false)
        {
            return Err(AppError::Unauthorized(
                "Account has been deactivated".to_string(),
            ));
        }

        Ok(Self {
            id: claims.sub,
            email: claims.email,
            role: claims.role,
        })
    }
}

/// RBAC extractor requiring `role == "admin"`.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthUser);

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.role != "admin" {
            return Err(AppError::Forbidden("Admin access required".to_string()));
        }
        Ok(Self(user))
    }
}
