use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::auth::AuthUser,
    models::{
        auth::{RegisterRequest, UpdateUserRequest, User},
        common::{ApiResponse, PaginatedResponse},
        pocket::{BulkActionRequest, BulkActionResponse},
    },
    services::{rbac as rbac_service, user as user_service},
    state::AppState,
    utils::query::ListQueryParams,
};

#[utoipa::path(
    get,
    path = "/api/v1/users",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(ListQueryParams),
    responses(
        (status = 200, description = "Paginated list of active users", body = PaginatedResponse<User>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn list_users(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ListQueryParams>,
) -> Result<Json<PaginatedResponse<User>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:read").await?;
    let (data, meta) = user_service::list_users(&state.db, query).await?;
    Ok(Json(PaginatedResponse::ok(data, meta)))
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    responses(
        (status = 200, description = "User details", body = ApiResponse<User>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "User not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn get_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:read").await?;
    let data = user_service::get_user(&state.db, id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/users",
    tag = "Users",
    security(("bearer_auth" = [])),
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "User created", body = ApiResponse<User>),
        (status = 400, description = "Validation failed", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 409, description = "Email already exists", body = crate::error::ErrorResponse)
    )
)]
pub async fn create_user(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<ApiResponse<User>>), AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:manage").await?;
    let data = user_service::create_user(&state.db, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

#[utoipa::path(
    patch,
    path = "/api/v1/users/{id}",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    request_body = UpdateUserRequest,
    responses(
        (status = 200, description = "User updated", body = ApiResponse<User>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "User not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn update_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateUserRequest>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:manage").await?;
    let data = user_service::update_user(&state.db, id, payload).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/{id}",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    responses(
        (status = 200, description = "User soft-deleted", body = ApiResponse<User>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "User not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn delete_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:manage").await?;
    let data = user_service::soft_delete_user(&state.db, &state.redis, &state.cache, id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/{id}/restore",
    tag = "Users",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    responses(
        (status = 200, description = "User restored", body = ApiResponse<User>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "Deleted user not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn restore_user(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<User>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:manage").await?;
    let data = user_service::restore_user(&state.db, &state.redis, &state.cache, id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/users/bulk-action",
    tag = "Users",
    security(("bearer_auth" = [])),
    request_body = BulkActionRequest,
    responses(
        (status = 200, description = "Bulk delete/restore applied to selected users", body = BulkActionResponse),
        (status = 400, description = "Invalid payload", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn bulk_action_users(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<BulkActionRequest>,
) -> Result<Json<BulkActionResponse>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "users:manage").await?;
    let affected =
        user_service::bulk_action_users(&state.db, &state.redis, &state.cache, payload).await?;
    Ok(Json(BulkActionResponse {
        success: true,
        affected,
    }))
}
