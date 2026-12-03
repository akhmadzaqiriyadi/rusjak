use std::io::Cursor;

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use rayon::prelude::*;
use rust_xlsxwriter::{Color, Format, Workbook};

use crate::{error::AppError, models::pocket::Pocket};

/// Computes total balance across pockets in parallel using `rayon`.
#[allow(dead_code)]
pub fn total_balance_parallel(pockets: &[Pocket]) -> i64 {
    pockets.par_iter().map(|p| p.balance).sum()
}

/// Parses an `.xlsx` byte buffer into `(name, balance)` rows.
/// Expects header row (`name` / `Name`, `balance` / `Balance`) or columns A=name, B=balance.
pub fn parse_pockets_xlsx(bytes: &[u8]) -> Result<Vec<(String, i64)>, AppError> {
    let mut workbook: Xlsx<_> = open_workbook_from_rs(Cursor::new(bytes))
        .map_err(|e| AppError::BadRequest(format!("Invalid XLSX file: {e}")))?;

    let first_sheet = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| AppError::BadRequest("XLSX workbook has no sheets".to_string()))?;

    let range = workbook
        .worksheet_range(&first_sheet)
        .map_err(|e| AppError::BadRequest(format!("Failed to read sheet: {e}")))?;

    let mut rows = Vec::new();
    for (idx, row) in range.rows().enumerate() {
        let name = row.first().map(cell_to_string).unwrap_or_default();
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            continue;
        }

        // Skip header row if first cell looks like "name"
        if idx == 0 && trimmed_name.eq_ignore_ascii_case("name") {
            continue;
        }

        let balance = row
            .get(1)
            .and_then(cell_to_i64)
            .ok_or_else(|| AppError::BadRequest(format!("Row {}: invalid balance", idx + 1)))?;

        if balance < 0 {
            return Err(AppError::BadRequest(format!(
                "Row {}: balance cannot be negative",
                idx + 1
            )));
        }

        rows.push((trimmed_name.to_string(), balance));
    }

    if rows.is_empty() {
        return Err(AppError::BadRequest(
            "No valid pocket rows found in XLSX".to_string(),
        ));
    }

    Ok(rows)
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::String(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => f.to_string(),
        Data::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn cell_to_i64(cell: &Data) -> Option<i64> {
    match cell {
        Data::Int(i) => Some(*i),
        Data::Float(f) => Some(*f as i64),
        Data::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// Exports pockets to a UTF-8 CSV byte buffer.
pub fn export_pockets_csv(pockets: &[Pocket]) -> Result<Vec<u8>, AppError> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(["id", "name", "balance", "created_at"])
        .map_err(|e| AppError::Internal(format!("CSV header error: {e}")))?;

    for p in pockets {
        writer
            .write_record([
                p.id.to_string(),
                p.name.clone(),
                p.balance.to_string(),
                p.created_at.to_rfc3339(),
            ])
            .map_err(|e| AppError::Internal(format!("CSV row error: {e}")))?;
    }

    writer
        .into_inner()
        .map_err(|e| AppError::Internal(format!("CSV flush error: {e}")))
}

fn xlsx_err<E: std::fmt::Display>(err: E) -> AppError {
    AppError::Internal(format!("XLSX write error: {err}"))
}

/// Exports pockets to an Excel (`.xlsx`) byte buffer.
pub fn export_pockets_xlsx(pockets: &[Pocket]) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();

    for (col, title) in ["ID", "Name", "Balance", "Created At"].iter().enumerate() {
        sheet
            .write_string(0, col as u16, *title)
            .map_err(xlsx_err)?;
    }

    for (idx, p) in pockets.iter().enumerate() {
        let row = (idx + 1) as u32;
        sheet
            .write_string(row, 0, p.id.to_string())
            .map_err(xlsx_err)?;
        sheet.write_string(row, 1, &p.name).map_err(xlsx_err)?;
        sheet
            .write_number(row, 2, p.balance as f64)
            .map_err(xlsx_err)?;
        sheet
            .write_string(row, 3, p.created_at.to_rfc3339())
            .map_err(xlsx_err)?;
    }

    workbook
        .save_to_buffer()
        .map_err(|e| AppError::Internal(format!("XLSX save error: {e}")))
}

/// Reusable column definition for dynamic `.xlsx` import templates.
pub struct XlsxTemplateColumn<'a> {
    pub header: &'a str,
    pub sample: &'a str,
    pub width: f64,
    pub description: &'a str,
}

/// Generates a styled, dynamic `.xlsx` import template with a `Template` sheet and an `Instructions` sheet.
pub fn generate_xlsx_template(
    sheet_name: &str,
    columns: &[XlsxTemplateColumn<'_>],
) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();

    let header_fmt = Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1E293B));

    let sample_fmt = Format::new().set_font_color(Color::RGB(0x475569));

    let sheet = workbook.add_worksheet();
    sheet
        .set_name(sheet_name)
        .map_err(|e| AppError::Internal(format!("XLSX sheet name error: {e}")))?;

    for (idx, col) in columns.iter().enumerate() {
        let col_idx = idx as u16;
        sheet
            .set_column_width(col_idx, col.width)
            .map_err(|e| AppError::Internal(format!("XLSX column width error: {e}")))?;
        sheet
            .write_string_with_format(0, col_idx, col.header, &header_fmt)
            .map_err(|e| AppError::Internal(format!("XLSX header error: {e}")))?;
        sheet
            .write_string_with_format(1, col_idx, col.sample, &sample_fmt)
            .map_err(|e| AppError::Internal(format!("XLSX sample error: {e}")))?;
    }

    let guide = workbook.add_worksheet();
    guide
        .set_name("Instructions")
        .map_err(|e| AppError::Internal(format!("XLSX guide name error: {e}")))?;
    guide.set_column_width(0, 22.0).ok();
    guide.set_column_width(1, 50.0).ok();
    guide
        .write_string_with_format(0, 0, "Column", &header_fmt)
        .ok();
    guide
        .write_string_with_format(0, 1, "Rules / Description", &header_fmt)
        .ok();

    for (idx, col) in columns.iter().enumerate() {
        let row = (idx + 1) as u32;
        guide.write_string(row, 0, col.header).ok();
        guide.write_string(row, 1, col.description).ok();
    }

    workbook
        .save_to_buffer()
        .map_err(|e| AppError::Internal(format!("XLSX template save error: {e}")))
}
