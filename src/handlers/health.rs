use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{error::AppError, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LivenessResponse {
    #[schema(example = true)]
    pub success: bool,
    #[schema(example = "alive")]
    pub status: &'static str,
    #[schema(example = "rusjak")]
    pub service: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    #[schema(example = true)]
    pub success: bool,
    #[schema(example = "ok")]
    pub status: &'static str,
    #[schema(example = "rusjak")]
    pub service: &'static str,
    #[schema(example = "connected")]
    pub database: &'static str,
    #[schema(example = "connected")]
    pub redis: &'static str,
}

/// Lightweight liveness probe (Kubernetes / Docker): does not hit DB/Redis.
#[utoipa::path(
    get,
    path = "/health/live",
    tag = "Health",
    responses(
        (status = 200, description = "Process is alive", body = LivenessResponse)
    )
)]
pub async fn liveness_check() -> Json<LivenessResponse> {
    Json(LivenessResponse {
        success: true,
        status: "alive",
        service: "rusjak",
    })
}

/// Readiness probe (`/health` and `/health/ready`): checks PostgreSQL & Redis.
#[utoipa::path(
    get,
    path = "/health",
    tag = "Health",
    responses(
        (status = 200, description = "Service, database, and cache health status", body = HealthResponse),
        (status = 500, description = "Database connection check failed", body = crate::error::ErrorResponse)
    )
)]
pub async fn health_check(State(state): State<AppState>) -> Result<Json<HealthResponse>, AppError> {
    sqlx::query("SELECT 1").execute(&state.db).await?;

    let redis_status = match &state.redis {
        Some(conn) => {
            let mut conn = conn.clone();
            match redis::cmd("PING").query_async::<String>(&mut conn).await {
                Ok(_) => "connected",
                Err(_) => "degraded",
            }
        }
        None => "disabled",
    };

    Ok(Json(HealthResponse {
        success: true,
        status: "ok",
        service: "rusjak",
        database: "connected",
        redis: redis_status,
    }))
}
