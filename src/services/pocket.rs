use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::pocket::{
        BulkActionRequest, BulkActionType, CreatePocketRequest, DebitPocketRequest,
        ExportQueryParams, Pocket,
    },
    repositories::pocket as pocket_repo,
    utils::{
        export::{
            XlsxTemplateColumn, export_pockets_csv, export_pockets_xlsx, generate_xlsx_template,
            parse_pockets_xlsx,
        },
        query::{
            ListQueryParams, MAX_PAGE_LIMIT, PaginationMeta, build_pagination_meta,
            prepare_list_query, sanitize_like_search,
        },
        validation::validate_dto,
    },
};

const POCKET_SORT_WHITELIST: &[(&str, &str)] = &[
    ("name", "name"),
    ("balance", "balance"),
    ("createdAt", "created_at"),
    ("updatedAt", "updated_at"),
];

pub async fn list_pockets(
    pool: &PgPool,
    user_id: Uuid,
    params: ListQueryParams,
) -> Result<(Vec<Pocket>, PaginationMeta), AppError> {
    let q = prepare_list_query(&params, POCKET_SORT_WHITELIST, "created_at");

    let (items, total) = pocket_repo::find_paginated_by_user(
        pool,
        user_id,
        q.search.as_deref(),
        q.sort_col,
        q.sort_dir,
        q.bounds,
    )
    .await?;

    let meta = build_pagination_meta(q.bounds, total);
    Ok((items, meta))
}

pub async fn create_pocket(
    pool: &PgPool,
    user_id: Uuid,
    req: CreatePocketRequest,
) -> Result<Pocket, AppError> {
    validate_dto(&req)?;
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest(
            "Pocket name cannot be blank".to_string(),
        ));
    }

    let id = Uuid::new_v4();
    Ok(pocket_repo::create(pool, id, user_id, name, req.balance).await?)
}

pub async fn debit_pocket(
    pool: &PgPool,
    user_id: Uuid,
    id: Uuid,
    req: DebitPocketRequest,
) -> Result<Pocket, AppError> {
    validate_dto(&req)?;

    if let Some(updated) = pocket_repo::debit_atomic(pool, id, user_id, req.amount).await? {
        return Ok(updated);
    }

    match pocket_repo::find_by_id_and_user(pool, id, user_id).await? {
        None => Err(AppError::NotFound(format!("Pocket '{id}' not found"))),
        Some(existing) => Err(AppError::BadRequest(format!(
            "Insufficient balance in '{}': remaining {}, requested {}",
            existing.name, existing.balance, req.amount
        ))),
    }
}

pub async fn soft_delete_pocket(
    pool: &PgPool,
    user_id: Uuid,
    id: Uuid,
) -> Result<Pocket, AppError> {
    pocket_repo::soft_delete(pool, id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Pocket '{id}' not found")))
}

pub async fn restore_pocket(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<Pocket, AppError> {
    pocket_repo::restore(pool, id, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Deleted pocket '{id}' not found")))
}

pub async fn bulk_action_pockets(
    pool: &PgPool,
    user_id: Uuid,
    req: BulkActionRequest,
) -> Result<u64, AppError> {
    validate_dto(&req)?;

    if matches!(req.action, BulkActionType::Credit | BulkActionType::Debit) {
        let amt = req.amount.unwrap_or(0);
        if amt <= 0 {
            return Err(AppError::BadRequest(
                "Amount must be greater than 0 for credit/debit bulk action".to_string(),
            ));
        }
    }

    Ok(pocket_repo::bulk_action(pool, user_id, &req.ids, req.action, req.amount).await?)
}

pub async fn import_pockets_xlsx(
    pool: &PgPool,
    user_id: Uuid,
    bytes: &[u8],
) -> Result<Vec<Pocket>, AppError> {
    let rows = parse_pockets_xlsx(bytes)?;
    if rows.len() > MAX_PAGE_LIMIT as usize {
        return Err(AppError::BadRequest(format!(
            "Maximum {MAX_PAGE_LIMIT} rows allowed per import"
        )));
    }
    Ok(pocket_repo::bulk_create(pool, user_id, &rows).await?)
}

pub async fn export_pockets(
    pool: &PgPool,
    user_id: Uuid,
    params: ExportQueryParams,
) -> Result<(Vec<u8>, &'static str, &'static str), AppError> {
    let search = sanitize_like_search(params.search.as_deref());
    let pockets =
        pocket_repo::find_all_active_for_export(pool, user_id, search.as_deref(), MAX_PAGE_LIMIT)
            .await?;

    match params.format.trim().to_ascii_lowercase().as_str() {
        "csv" => Ok((
            export_pockets_csv(&pockets)?,
            "text/csv; charset=utf-8",
            "pockets.csv",
        )),
        _ => Ok((
            export_pockets_xlsx(&pockets)?,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "pockets.xlsx",
        )),
    }
}

pub fn generate_import_template() -> Result<Vec<u8>, AppError> {
    let columns = [
        XlsxTemplateColumn {
            header: "name",
            sample: "Bismillah Zaqi Bisa",
            width: 28.0,
            description: "Required. Pocket name (1-100 characters).",
        },
        XlsxTemplateColumn {
            header: "balance",
            sample: "500000",
            width: 18.0,
            description: "Required. Initial balance (integer >= 0).",
        },
    ];

    generate_xlsx_template("Pockets", &columns)
}
