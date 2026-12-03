use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    middleware::auth::AuthUser,
    models::{
        common::{ApiResponse, PaginatedResponse},
        pocket::{
            BulkActionRequest, BulkActionResponse, CreatePocketRequest, DebitPocketRequest,
            ExportQueryParams, ImportPocketsResponse, Pocket,
        },
    },
    services::{audit as audit_service, pocket as pocket_service, rbac as rbac_service},
    state::AppState,
    utils::query::ListQueryParams,
};

#[utoipa::path(
    get,
    path = "/api/v1/pockets",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    params(ListQueryParams),
    responses(
        (status = 200, description = "Paginated list of user's active pockets", body = PaginatedResponse<Pocket>),
        (status = 401, description = "Unauthorized", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 500, description = "Internal server error", body = crate::error::ErrorResponse)
    )
)]
pub async fn list_pockets(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ListQueryParams>,
) -> Result<Json<PaginatedResponse<Pocket>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:read").await?;
    let (data, meta) = pocket_service::list_pockets(&state.db, user.id, query).await?;
    Ok(Json(PaginatedResponse::ok(data, meta)))
}

#[utoipa::path(
    post,
    path = "/api/v1/pockets",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    request_body = CreatePocketRequest,
    responses(
        (status = 201, description = "Pocket created", body = ApiResponse<Pocket>),
        (status = 400, description = "Validation failed", body = crate::error::ErrorResponse),
        (status = 401, description = "Unauthorized", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 500, description = "Internal server error", body = crate::error::ErrorResponse)
    )
)]
pub async fn create_pocket(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<CreatePocketRequest>,
) -> Result<(StatusCode, Json<ApiResponse<Pocket>>), AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:create").await?;
    let data = pocket_service::create_pocket(&state.db, user.id, payload).await?;
    Ok((StatusCode::CREATED, Json(ApiResponse::ok(data))))
}

#[utoipa::path(
    post,
    path = "/api/v1/pockets/{id}/debit",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Pocket UUID")),
    request_body = DebitPocketRequest,
    responses(
        (status = 200, description = "Pocket debited", body = ApiResponse<Pocket>),
        (status = 400, description = "Insufficient balance or invalid amount", body = crate::error::ErrorResponse),
        (status = 401, description = "Unauthorized", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "Pocket not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn debit_pocket(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<DebitPocketRequest>,
) -> Result<Json<ApiResponse<Pocket>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:debit").await?;
    let data = pocket_service::debit_pocket(&state.db, user.id, id, payload).await?;
    audit_service::record(
        state.db.clone(),
        Some(user.id),
        "POCKET_DEBIT",
        "pockets",
        Some(id.to_string()),
        serde_json::json!({ "remainingBalance": data.balance }),
    );
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/pockets/{id}",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Pocket UUID")),
    responses(
        (status = 200, description = "Pocket soft-deleted", body = ApiResponse<Pocket>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "Pocket not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn delete_pocket(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Pocket>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:delete").await?;
    let data = pocket_service::soft_delete_pocket(&state.db, user.id, id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/pockets/{id}/restore",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    params(("id" = Uuid, Path, description = "Pocket UUID")),
    responses(
        (status = 200, description = "Pocket restored", body = ApiResponse<Pocket>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse),
        (status = 404, description = "Deleted pocket not found", body = crate::error::ErrorResponse)
    )
)]
pub async fn restore_pocket(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Pocket>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:delete").await?;
    let data = pocket_service::restore_pocket(&state.db, user.id, id).await?;
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    post,
    path = "/api/v1/pockets/bulk-action",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    request_body = BulkActionRequest,
    responses(
        (status = 200, description = "Bulk action applied to selected rows", body = BulkActionResponse),
        (status = 400, description = "Invalid payload", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn bulk_action_pockets(
    State(state): State<AppState>,
    user: AuthUser,
    Json(payload): Json<BulkActionRequest>,
) -> Result<Json<BulkActionResponse>, AppError> {
    let required_perm = match payload.action {
        crate::models::pocket::BulkActionType::Delete
        | crate::models::pocket::BulkActionType::Restore => "pockets:delete",
        crate::models::pocket::BulkActionType::Credit => "pockets:create",
        crate::models::pocket::BulkActionType::Debit => "pockets:debit",
    };
    rbac_service::authorize(&state.db, &state.redis, user.id, required_perm).await?;

    let affected = pocket_service::bulk_action_pockets(&state.db, user.id, payload).await?;
    Ok(Json(BulkActionResponse {
        success: true,
        affected,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/pockets/import",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "Pockets imported from XLSX", body = ImportPocketsResponse),
        (status = 400, description = "Invalid XLSX file", body = crate::error::ErrorResponse),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn import_pockets(
    State(state): State<AppState>,
    user: AuthUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<ImportPocketsResponse>), AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:import").await?;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart error: {e}")))?
    {
        if field.name() == Some("file") || field.file_name().is_some() {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Failed reading file: {e}")))?;
            let data = pocket_service::import_pockets_xlsx(&state.db, user.id, &bytes).await?;
            return Ok((
                StatusCode::CREATED,
                Json(ImportPocketsResponse {
                    success: true,
                    imported: data.len(),
                    data,
                }),
            ));
        }
    }

    Err(AppError::BadRequest(
        "Missing 'file' field in multipart upload".to_string(),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/pockets/export",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    params(ExportQueryParams),
    responses(
        (status = 200, description = "Export pockets as XLSX or CSV"),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn export_pockets(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ExportQueryParams>,
) -> Result<impl IntoResponse, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:export").await?;
    let (bytes, content_type, filename) =
        pocket_service::export_pockets(&state.db, user.id, query).await?;

    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        bytes,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/pockets/import-template",
    tag = "Pockets",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Download styled XLSX import template with Instructions sheet"),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn download_import_template(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "pockets:import").await?;
    let bytes = pocket_service::generate_import_template()?;

    Ok((
        [
            (
                header::CONTENT_TYPE,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"pockets_import_template.xlsx\"".to_string(),
            ),
        ],
        bytes,
    ))
}
