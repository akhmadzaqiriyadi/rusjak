use axum::{
    Router,
    routing::{get, post},
};

use crate::{
    handlers::auth::{login, logout, me, refresh, register},
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/me", get(me))
}
