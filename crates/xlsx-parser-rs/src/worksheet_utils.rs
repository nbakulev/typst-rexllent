use std::collections::HashSet;
use umya_spreadsheet::Worksheet;

use crate::utils::parse_cell_reference;

pub fn get_table_dimensions(worksheet: &Worksheet) -> Result<(u32, u32), String> {
    let mut max_col = 0;
    let mut max_row = 0;

    for cell in worksheet.get_cell_collection() {
        let (col_num, row_num) = parse_cell_reference(&cell.get_coordinate().to_string());
        max_col = max_col.max(col_num);
        max_row = max_row.max(row_num);
    }

    if max_col == 0 || max_row == 0 {
        return Err("No data found in the worksheet".to_string());
    }

    Ok((max_col, max_row))
}

pub fn get_column_widths(
    worksheet: &Worksheet,
    max_col: u32,
    default_width: f64,
    column_mapping: Option<&Vec<u32>>,
) -> Vec<f64> {
    if let Some(mapping) = column_mapping {
        // Return widths only for selected columns
        let all_widths = get_all_column_widths(worksheet, max_col, default_width);
        mapping
            .iter()
            .map(|&col_num| {
                let idx = (col_num - 1) as usize;
                if idx < all_widths.len() {
                    all_widths[idx]
                } else {
                    default_width
                }
            })
            .collect()
    } else {
        get_all_column_widths(worksheet, max_col, default_width)
    }
}

fn get_all_column_widths(worksheet: &Worksheet, max_col: u32, default_width: f64) -> Vec<f64> {
    let mut columns = vec![default_width; max_col as usize];
    for col in worksheet.get_column_dimensions() {
        let col_idx = *col.get_col_num() as usize - 1;
        if col_idx < columns.len() {
            columns[col_idx] = *col.get_width();
        }
    }
    columns
}

pub fn get_row_heights(worksheet: &Worksheet, max_row: u32, default_height: f64) -> Vec<f64> {
    let mut rows = vec![default_height; max_row as usize];
    for row in worksheet.get_row_dimensions() {
        let row_idx = (*row.get_row_num() as usize) - 1;
        if row_idx < rows.len() {
            rows[row_idx] = *row.get_height();
        }
    }
    rows
}

/// Returns a set of hidden row numbers (1-based).
pub fn get_hidden_rows(worksheet: &Worksheet, max_row: u32) -> HashSet<u32> {
    let mut hidden = HashSet::new();
    for row_dim in worksheet.get_row_dimensions() {
        let row_num = *row_dim.get_row_num();
        if row_num <= max_row && *row_dim.get_hidden() {
            hidden.insert(row_num);
        }
    }
    hidden
}

/// Returns a set of hidden column numbers (1-based).
pub fn get_hidden_columns(worksheet: &Worksheet, max_col: u32) -> HashSet<u32> {
    let mut hidden = HashSet::new();
    for col_dim in worksheet.get_column_dimensions() {
        let col_num = *col_dim.get_col_num();
        if col_num <= max_col && *col_dim.get_hidden() {
            hidden.insert(col_num);
        }
    }
    hidden
}
