use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::auth::AuthUser,
    models::{
        auth::MessageResponse,
        common::ApiResponse,
        rbac::{
            AssignRolePermissionsRequest, AssignUserRolesRequest, CreateMenuRequest,
            CreatePermissionRequest, CreateRoleRequest, MenuItem, Permission, Role,
        },
    },
    services::rbac as rbac_service,
    state::AppState,
};

#[utoipa::path(
    get,
    path = "/api/v1/rbac/menus/my",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Menus accessible to current user", body = ApiResponse<Vec<MenuItem>>),
        (status = 401, description = "Unauthorized", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn my_menus(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Vec<MenuItem>>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "menus:read").await?;
    let data = rbac_service::get_my_menus(&state.db, user.id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/rbac/menus",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    request_body = CreateMenuRequest,
    responses(
        (status = 201, description = "Menu created", body = ApiResponse<MenuItem>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn create_menu(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateMenuRequest>,
) -> Result<(StatusCode, Json<ApiResponse<MenuItem>>), AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    let data = rbac_service::create_menu(&state.db, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

#[utoipa::path(
    get,
    path = "/api/v1/rbac/roles",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List all roles", body = ApiResponse<Vec<Role>>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn list_roles(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Vec<Role>>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    let data = rbac_service::list_roles(&state.db).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/rbac/roles",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    request_body = CreateRoleRequest,
    responses(
        (status = 201, description = "Role created", body = ApiResponse<Role>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn create_role(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreateRoleRequest>,
) -> Result<(StatusCode, Json<ApiResponse<Role>>), AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    let data = rbac_service::create_role(&state.db, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

#[utoipa::path(
    get,
    path = "/api/v1/rbac/permissions",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "List all permissions", body = ApiResponse<Vec<Permission>>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn list_permissions(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<ApiResponse<Vec<Permission>>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    let data = rbac_service::list_permissions(&state.db).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/rbac/permissions",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    request_body = CreatePermissionRequest,
    responses(
        (status = 201, description = "Permission created", body = ApiResponse<Permission>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn create_permission(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreatePermissionRequest>,
) -> Result<(StatusCode, Json<ApiResponse<Permission>>), AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    let data = rbac_service::create_permission(&state.db, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

#[utoipa::path(
    put,
    path = "/api/v1/rbac/roles/{id}/permissions",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Role UUID")),
    request_body = AssignRolePermissionsRequest,
    responses(
        (status = 200, description = "Role permissions updated", body = MessageResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn assign_role_permissions(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<AssignRolePermissionsRequest>,
) -> Result<Json<MessageResponse>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    rbac_service::assign_role_permissions(&state.db, &state.redis, id, payload).await?;
    Ok(Json(MessageResponse {
        success: true,
        message: "Role permissions updated".to_string(),
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/rbac/users/{id}/roles",
    tag = "RBAC",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "User UUID")),
    request_body = AssignUserRolesRequest,
    responses(
        (status = 200, description = "User roles updated", body = MessageResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn assign_user_roles(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<AssignUserRolesRequest>,
) -> Result<Json<MessageResponse>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "rbac:manage").await?;
    rbac_service::assign_user_roles(&state.db, &state.redis, id, payload).await?;
    Ok(Json(MessageResponse {
        success: true,
        message: "User roles updated".to_string(),
    }))
}
