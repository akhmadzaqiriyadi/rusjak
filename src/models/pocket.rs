use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Clone, Debug, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Pocket {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    #[schema(example = "Bismillah Zaqi Bisa")]
    pub name: String,
    #[schema(example = 864000)]
    pub balance: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePocketRequest {
    #[validate(length(min = 1, max = 100, message = "Pocket name must be 1-100 characters"))]
    #[schema(example = "Bismillah Zaqi Bisa")]
    pub name: String,

    #[validate(range(min = 0, message = "Initial balance cannot be negative"))]
    #[schema(example = 1500000)]
    pub balance: i64,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DebitPocketRequest {
    #[validate(range(min = 1, message = "Debit amount must be at least 1"))]
    #[schema(example = 17000)]
    pub amount: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum BulkActionType {
    Delete,
    Restore,
    Credit,
    Debit,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BulkActionRequest {
    #[validate(length(min = 1, max = 1000, message = "Select between 1 and 1000 IDs"))]
    pub ids: Vec<Uuid>,
    pub action: BulkActionType,
    #[schema(example = 10000)]
    pub amount: Option<i64>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ExportQueryParams {
    #[serde(default = "default_export_format")]
    pub format: String,
    pub search: Option<String>,
}

fn default_export_format() -> String {
    "xlsx".to_string()
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BulkActionResponse {
    #[schema(example = true)]
    pub success: bool,
    #[schema(example = 3)]
    pub affected: u64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ImportPocketsResponse {
    #[schema(example = true)]
    pub success: bool,
    #[schema(example = 5)]
    pub imported: usize,
    pub data: Vec<Pocket>,
}
