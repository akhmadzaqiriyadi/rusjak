use axum::{
    Router,
    routing::{get, post},
};

use crate::{
    handlers::user::{
        bulk_action_users, create_user, delete_user, get_user, list_users, restore_user,
        update_user,
    },
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list_users).post(create_user))
        .route("/bulk-action", post(bulk_action_users))
        .route(
            "/{id}",
            get(get_user).patch(update_user).delete(delete_user),
        )
        .route("/{id}/restore", post(restore_user))
}
