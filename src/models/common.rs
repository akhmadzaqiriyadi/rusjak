use serde::Serialize;
use utoipa::ToSchema;

use crate::utils::query::PaginationMeta;

/// Generic single-item / object API response wrapper.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T: Serialize> {
    #[schema(example = true)]
    pub success: bool,
    pub data: T,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data,
        }
    }
}

/// Generic paginated list API response wrapper.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaginatedResponse<T: Serialize> {
    #[schema(example = true)]
    pub success: bool,
    pub data: Vec<T>,
    pub meta: PaginationMeta,
}

impl<T: Serialize> PaginatedResponse<T> {
    pub fn ok(data: Vec<T>, meta: PaginationMeta) -> Self {
        Self {
            success: true,
            data,
            meta,
        }
    }
}
