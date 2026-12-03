use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Clone, Debug, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: Uuid,
    #[schema(example = "finance_manager")]
    pub slug: String,
    #[schema(example = "Finance Manager")]
    pub name: String,
    #[schema(example = "Can view and approve pockets")]
    pub description: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Permission {
    pub id: Uuid,
    #[schema(example = "pockets:export")]
    pub code: String,
    #[schema(example = "Export pockets to CSV/XLSX")]
    pub description: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MenuItem {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    #[schema(example = "pockets")]
    pub code: String,
    #[schema(example = "Pockets")]
    pub label: String,
    #[schema(example = "/pockets")]
    pub path: String,
    #[schema(example = "wallet")]
    pub icon: String,
    #[schema(example = 2)]
    pub sort_order: i32,
    #[schema(example = "pockets:read")]
    pub permission_code: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateRoleRequest {
    #[validate(length(min = 2, max = 50, message = "Slug must be 2-50 chars"))]
    #[schema(example = "finance_manager")]
    pub slug: String,
    #[validate(length(min = 2, max = 100, message = "Name must be 2-100 chars"))]
    #[schema(example = "Finance Manager")]
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePermissionRequest {
    #[validate(length(min = 3, max = 100, message = "Permission code must be 3-100 chars"))]
    #[schema(example = "pockets:export")]
    pub code: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateMenuRequest {
    pub parent_id: Option<Uuid>,
    #[validate(length(min = 2, max = 100, message = "Menu code must be 2-100 chars"))]
    #[schema(example = "reports")]
    pub code: String,
    #[validate(length(min = 2, max = 100, message = "Label must be 2-100 chars"))]
    #[schema(example = "Reports")]
    pub label: String,
    #[validate(length(min = 1, max = 255, message = "Path is required"))]
    #[schema(example = "/reports")]
    pub path: String,
    #[serde(default = "default_icon")]
    #[schema(example = "bar-chart")]
    pub icon: String,
    #[serde(default)]
    pub sort_order: i32,
    pub permission_code: Option<String>,
}

fn default_icon() -> String {
    "circle".to_string()
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignRolePermissionsRequest {
    pub permission_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignUserRolesRequest {
    pub role_ids: Vec<Uuid>,
}
