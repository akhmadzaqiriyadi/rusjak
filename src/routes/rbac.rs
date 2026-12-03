use axum::{
    Router,
    routing::{get, put},
};

use crate::{
    handlers::rbac::{
        assign_role_permissions, assign_user_roles, create_menu, create_permission, create_role,
        list_permissions, list_roles, my_menus,
    },
    state::AppState,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/menus/my", get(my_menus))
        .route("/menus", axum::routing::post(create_menu))
        .route("/roles", get(list_roles).post(create_role))
        .route("/roles/{id}/permissions", put(assign_role_permissions))
        .route(
            "/permissions",
            get(list_permissions).post(create_permission),
        )
        .route("/users/{id}/roles", put(assign_user_roles))
}
