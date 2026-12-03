use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, post},
};

use crate::{
    handlers::pocket::{
        bulk_action_pockets, create_pocket, debit_pocket, delete_pocket, download_import_template,
        export_pockets, import_pockets, list_pockets, restore_pocket,
    },
    state::AppState,
};

const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024; // 10 MB

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_pockets).post(create_pocket))
        .route("/bulk-action", post(bulk_action_pockets))
        .route(
            "/import",
            post(import_pockets).layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES)),
        )
        .route("/import-template", get(download_import_template))
        .route("/export", get(export_pockets))
        .route("/{id}", delete(delete_pocket))
        .route("/{id}/debit", post(debit_pocket))
        .route("/{id}/restore", post(restore_pocket))
}
