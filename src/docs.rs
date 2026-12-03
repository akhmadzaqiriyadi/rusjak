use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::{
    error::ErrorResponse,
    handlers::{auth, health, pocket, rbac, system, user},
    models::{
        auth::{
            AuthData, LoginRequest, MeData, MessageResponse, RefreshTokenRequest, RegisterRequest,
            UpdateUserRequest, User,
        },
        pocket::{
            BulkActionRequest, BulkActionResponse, BulkActionType, CreatePocketRequest,
            DebitPocketRequest, ImportPocketsResponse, Pocket,
        },
        rbac::{
            AssignRolePermissionsRequest, AssignUserRolesRequest, CreateMenuRequest,
            CreatePermissionRequest, CreateRoleRequest, MenuItem, Permission, Role,
        },
        system::{
            AuditLog, BackupMenu, BackupPermission, BackupPocket, BackupRole, BackupRolePermission,
            BackupSnapshot, BackupUser, BackupUserRole, RestoreSummary,
        },
    },
    utils::query::PaginationMeta,
};

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearer_auth",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rusjak API",
        version = "0.1.0",
        description = "Zaqi's production-ready Rust backend boilerplate (Axum + SQLx + JWT/Refresh + Dynamic RBAC + Soft Delete + Bulk Actions + XLSX Import/Export + Scalar)"
    ),
    modifiers(&SecurityAddon),
    paths(
        health::liveness_check,
        health::health_check,
        auth::register,
        auth::login,
        auth::refresh,
        auth::logout,
        auth::me,
        pocket::list_pockets,
        pocket::create_pocket,
        pocket::debit_pocket,
        pocket::delete_pocket,
        pocket::restore_pocket,
        pocket::bulk_action_pockets,
        pocket::import_pockets,
        pocket::download_import_template,
        pocket::export_pockets,
        rbac::my_menus,
        rbac::create_menu,
        rbac::list_roles,
        rbac::create_role,
        rbac::assign_role_permissions,
        rbac::list_permissions,
        rbac::create_permission,
        rbac::assign_user_roles,
        user::list_users,
        user::get_user,
        user::create_user,
        user::update_user,
        user::delete_user,
        user::restore_user,
        user::bulk_action_users,
        system::download_backup,
        system::restore_backup,
        system::list_audit_logs,
    ),
    components(schemas(
        health::LivenessResponse,
        health::HealthResponse,
        User,
        RegisterRequest,
        LoginRequest,
        RefreshTokenRequest,
        UpdateUserRequest,
        AuthData,
        MeData,
        MessageResponse,
        Pocket,
        CreatePocketRequest,
        DebitPocketRequest,
        BulkActionType,
        BulkActionRequest,
        BulkActionResponse,
        ImportPocketsResponse,
        PaginationMeta,
        Role,
        Permission,
        MenuItem,
        CreateRoleRequest,
        CreatePermissionRequest,
        CreateMenuRequest,
        AssignRolePermissionsRequest,
        AssignUserRolesRequest,
        BackupRole,
        BackupPermission,
        BackupMenu,
        BackupRolePermission,
        BackupUser,
        BackupUserRole,
        BackupPocket,
        BackupSnapshot,
        RestoreSummary,
        AuditLog,
        ErrorResponse,
    )),
    tags(
        (name = "Health", description = "Service, database, and cache health checks"),
        (name = "Auth", description = "Registration, JWT login, refresh token rotation, logout & profile"),
        (name = "Pockets", description = "Protected pocket management with soft delete, bulk actions & XLSX import/export"),
        (name = "RBAC", description = "Dynamic roles, permissions, and accessible menus"),
        (name = "Users", description = "Admin user management (CRUD, soft delete, restore, bulk actions)"),
        (name = "System", description = "Full JSON data backup & atomic restore")
    )
)]
pub struct ApiDoc;
