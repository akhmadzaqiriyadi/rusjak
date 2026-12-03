use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::AppError;

pub const MAX_PAGE_LIMIT: i64 = 10_000;
pub const DEFAULT_PAGE_LIMIT: i64 = 20;

/// Reusable pagination, search, and sort query parameters for list endpoints.
#[derive(Debug, Clone, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
pub struct ListQueryParams {
    #[serde(default = "default_page")]
    pub page: i64,
    #[serde(default = "default_limit")]
    pub limit: i64,
    pub search: Option<String>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
}

fn default_page() -> i64 {
    1
}

fn default_limit() -> i64 {
    DEFAULT_PAGE_LIMIT
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PaginationMeta {
    #[schema(example = 1)]
    pub page: i64,
    #[schema(example = 20)]
    pub limit: i64,
    #[schema(example = 42)]
    pub total: i64,
    #[schema(example = 3)]
    pub total_pages: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct PageBounds {
    pub page: i64,
    pub limit: i64,
    pub offset: i64,
}

/// Clamps `page` (>= 1) and `limit` (1..=10,000) and computes SQL `OFFSET`.
pub fn resolve_pagination(page: i64, limit: i64) -> PageBounds {
    let safe_page = page.max(1);
    let safe_limit = limit.clamp(1, MAX_PAGE_LIMIT);
    let offset = (safe_page - 1) * safe_limit;
    PageBounds {
        page: safe_page,
        limit: safe_limit,
        offset,
    }
}

pub fn build_pagination_meta(bounds: PageBounds, total: i64) -> PaginationMeta {
    let total_pages = if total <= 0 {
        0
    } else {
        (total + bounds.limit - 1) / bounds.limit
    };
    PaginationMeta {
        page: bounds.page,
        limit: bounds.limit,
        total,
        total_pages,
    }
}

/// Escapes SQL LIKE/ILIKE wildcard characters (`%`, `_`, `\`) and wraps in `%...%`.
/// Returns `None` if input is empty/whitespace.
pub fn sanitize_like_search(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let escaped = trimmed
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Some(format!("%{escaped}%"))
}

/// Resolves a safe SQL `ORDER BY <col> <ASC|DESC>` clause using a strict column whitelist.
pub fn resolve_sort<'a>(
    sort_by: Option<&str>,
    sort_dir: Option<&str>,
    whitelist: &[(&str, &'a str)],
    default_col: &'a str,
) -> (&'a str, &'static str) {
    let col = sort_by
        .and_then(|key| {
            whitelist
                .iter()
                .find(|(allowed, _)| allowed.eq_ignore_ascii_case(key.trim()))
                .map(|(_, sql_col)| *sql_col)
        })
        .unwrap_or(default_col);

    let dir = match sort_dir.map(|d| d.trim().to_ascii_uppercase()).as_deref() {
        Some("ASC") => "ASC",
        _ => "DESC",
    };

    (col, dir)
}

/// Prepared, SQL-injection-safe pagination, search, and sort parameters.
#[derive(Debug, Clone)]
pub struct PreparedListQuery<'a> {
    pub bounds: PageBounds,
    pub search: Option<String>,
    pub sort_col: &'a str,
    pub sort_dir: &'static str,
}

/// Single-call helper to sanitize and resolve pagination, search, and sort for any list endpoint.
pub fn prepare_list_query<'a>(
    params: &ListQueryParams,
    whitelist: &[(&str, &'a str)],
    default_col: &'a str,
) -> PreparedListQuery<'a> {
    let bounds = resolve_pagination(params.page, params.limit);
    let search = sanitize_like_search(params.search.as_deref());
    let (sort_col, sort_dir) = resolve_sort(
        params.sort_by.as_deref(),
        params.sort_dir.as_deref(),
        whitelist,
        default_col,
    );

    PreparedListQuery {
        bounds,
        search,
        sort_col,
        sort_dir,
    }
}

#[allow(dead_code)]
pub type DateRange = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

/// Validates an optional RFC3339 date range (`start <= end`).
#[allow(dead_code)]
pub fn parse_date_range(start: Option<&str>, end: Option<&str>) -> Result<DateRange, AppError> {
    let start_dt = match start.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(
            DateTime::parse_from_rfc3339(s)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| AppError::BadRequest("Invalid startDate (expected RFC3339)".into()))?,
        ),
        None => None,
    };

    let end_dt = match end.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(
            DateTime::parse_from_rfc3339(s)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| AppError::BadRequest("Invalid endDate (expected RFC3339)".into()))?,
        ),
        None => None,
    };

    if let (Some(s), Some(e)) = (start_dt, end_dt)
        && s > e
    {
        return Err(AppError::BadRequest(
            "startDate must be before or equal to endDate".into(),
        ));
    }

    Ok((start_dt, end_dt))
}
