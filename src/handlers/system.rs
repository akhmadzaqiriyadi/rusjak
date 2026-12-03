use axum::{
    Json,
    extract::{Query, State},
    http::header,
    response::IntoResponse,
};

use crate::{
    error::AppError,
    middleware::auth::AuthUser,
    models::{
        common::{ApiResponse, PaginatedResponse},
        system::{AuditLog, BackupSnapshot, RestoreSummary},
    },
    services::{audit as audit_service, rbac as rbac_service, system as system_service},
    state::AppState,
    utils::query::ListQueryParams,
};

#[utoipa::path(
    get,
    path = "/api/v1/system/backup",
    tag = "System",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Download full JSON backup snapshot", body = BackupSnapshot),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn download_backup(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "system:backup").await?;
    let snapshot = system_service::export_backup(&state.db).await?;
    let json_bytes = serde_json::to_vec_pretty(&snapshot)
        .map_err(|e| AppError::Internal(format!("Backup serialization error: {e}")))?;

    Ok((
        [
            (header::CONTENT_TYPE, "application/json".to_string()),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"rusjak_backup.json\"".to_string(),
            ),
        ],
        json_bytes,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/system/restore",
    tag = "System",
    security(("bearer_auth" = [])),
    request_body = BackupSnapshot,
    responses(
        (status = 200, description = "Backup restored atomically", body = ApiResponse<RestoreSummary>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn restore_backup(
    State(state): State<AppState>,
    user: AuthUser,
    Json(snapshot): Json<BackupSnapshot>,
) -> Result<Json<ApiResponse<RestoreSummary>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "system:backup").await?;
    let data = system_service::restore_backup(&state.db, &state.redis, snapshot).await?;
    audit_service::record(
        state.db.clone(),
        Some(user.id),
        "SYSTEM_RESTORE",
        "system",
        None,
        serde_json::json!({ "pockets": data.pockets, "users": data.users }),
    );
    Ok(Json(ApiResponse::ok(data)))
}

#[utoipa::path(
    get,
    path = "/api/v1/system/audit-logs",
    tag = "System",
    security(("bearer_auth" = [])),
    params(ListQueryParams),
    responses(
        (status = 200, description = "Paginated system audit logs", body = PaginatedResponse<AuditLog>),
        (status = 403, description = "Forbidden", body = crate::error::ErrorResponse)
    )
)]
pub async fn list_audit_logs(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<ListQueryParams>,
) -> Result<Json<PaginatedResponse<AuditLog>>, AppError> {
    rbac_service::authorize(&state.db, &state.redis, user.id, "audit:read").await?;
    let (data, meta) = audit_service::list_audit_logs(&state.db, query).await?;
    Ok(Json(PaginatedResponse::ok(data, meta)))
}
