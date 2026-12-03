use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};

use crate::{
    handlers::system::{download_backup, list_audit_logs, restore_backup},
    state::AppState,
};

const MAX_RESTORE_BYTES: usize = 10 * 1024 * 1024; // 10 MB

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/backup", get(download_backup))
        .route(
            "/restore",
            post(restore_backup).layer(DefaultBodyLimit::max(MAX_RESTORE_BYTES)),
        )
        .route("/audit-logs", get(list_audit_logs))
}
