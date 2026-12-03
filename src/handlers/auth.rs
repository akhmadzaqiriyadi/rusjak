use axum::{Json, extract::State, http::StatusCode};

use crate::{
    error::AppError,
    middleware::auth::AuthUser,
    models::{
        auth::{
            AuthData, LoginRequest, MeData, MessageResponse, RefreshTokenRequest, RegisterRequest,
        },
        common::ApiResponse,
    },
    services::{audit as audit_service, auth as auth_service},
    state::AppState,
};

#[utoipa::path(
    post,
    path = "/api/v1/auth/register",
    tag = "Auth",
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "User registered", body = ApiResponse<AuthData>),
        (status = 400, description = "Validation failed", body = crate::error::ErrorResponse),
        (status = 409, description = "Email already registered", body = crate::error::ErrorResponse),
        (status = 500, description = "Internal server error", body = crate::error::ErrorResponse)
    )
)]
pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<ApiResponse<AuthData>>), AppError> {
    let data = auth_service::register(&state.db, &state.redis, &state.config, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    tag = "Auth",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login successful", body = ApiResponse<AuthData>),
        (status = 400, description = "Validation failed", body = crate::error::ErrorResponse),
        (status = 401, description = "Invalid credentials", body = crate::error::ErrorResponse),
        (status = 500, description = "Internal server error", body = crate::error::ErrorResponse)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<ApiResponse<AuthData>>, AppError> {
    let email_for_audit = payload.email.trim().to_lowercase();
    match auth_service::login(
        &state.db,
        &state.redis,
        &state.cache,
        &state.config,
        payload,
    )
    .await
    {
        Ok(data) => Ok(Json(ApiResponse::ok(data))),
        Err(err) => {
            audit_service::record(
                state.db.clone(),
                None,
                "LOGIN_FAILED",
                "auth",
                None,
                serde_json::json!({ "email": email_for_audit }),
            );
            Err(err)
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    tag = "Auth",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Current authenticated user profile, permissions & menus", body = ApiResponse<MeData>),
        (status = 401, description = "Unauthorized", body = crate::error::ErrorResponse),
        (status = 404, description = "User not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn me(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<MeData>>, AppError> {
    let data = auth_service::get_me(&state.db, &state.redis, user.id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    tag = "Auth",
    request_body = RefreshTokenRequest,
    responses(
        (status = 200, description = "Tokens rotated", body = ApiResponse<AuthData>),
        (status = 400, description = "Validation failed", body = crate::error::ErrorResponse),
        (status = 401, description = "Invalid or expired refresh token", body = crate::error::ErrorResponse),
        (status = 500, description = "Internal server error", body = crate::error::ErrorResponse)
    )
)]
pub async fn refresh(
    State(state): State<AppState>,
    Json(payload): Json<RefreshTokenRequest>,
) -> Result<Json<ApiResponse<AuthData>>, AppError> {
    let data = auth_service::refresh(&state.db, &state.redis, &state.config, payload).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    tag = "Auth",
    security(("bearer_auth" = [])),
    request_body = RefreshTokenRequest,
    responses(
        (status = 200, description = "Logged out successfully", body = MessageResponse),
        (status = 400, description = "Validation failed", body = crate::error::ErrorResponse),
        (status = 401, description = "Unauthorized", body = crate::error::ErrorResponse)
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    _user: AuthUser,
    Json(payload): Json<RefreshTokenRequest>,
) -> Result<Json<MessageResponse>, AppError> {
    auth_service::logout(&state.redis, payload).await?;
    Ok(Json(MessageResponse {
        success: true,
        message: "Logged out successfully".to_string(),
    }))
}
