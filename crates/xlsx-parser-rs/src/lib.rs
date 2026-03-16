use typst_wasm_protocol::wasm_export;

use std::{io::Cursor, str};
use umya_spreadsheet::{reader, Cell, Spreadsheet};
mod cell_utils;
mod data_structures;
mod utils;
mod worksheet_utils;
// mod tests;

use cell_utils::*;
use data_structures::*;
use utils::*;
use worksheet_utils::*;

/// Returns a TOML-encoded list of sheet names from the workbook.
#[wasm_export]
pub fn get_sheets(bytes: &[u8]) -> Result<String, String> {
    let file = Cursor::new(bytes);
    let book: Spreadsheet = reader::xlsx::read_reader(file, true)
        .map_err(|e| format!("Failed to read Excel file: {}", e))?;

    let names: Vec<String> = book
        .get_sheet_collection()
        .iter()
        .map(|s| s.get_name().to_string())
        .collect();

    let wrapper = SheetList { sheets: names };
    toml::to_string(&wrapper).map_err(|e| format!("Failed to serialize sheet list: {}", e))
}

#[wasm_export]
pub fn to_typst(
    bytes: &[u8],
    sheet_index: &[u8],
    sheet_name: &[u8],
    parse_alignment: &[u8],
    parse_border: &[u8],
    parse_bg_color: &[u8],
    parse_font_style: &[u8],
    columns: &[u8],
    row_range: &[u8],
    skip_hidden: &[u8],
) -> Result<String, String> {
    // Parse arguments from byte arrays
    let sheet_index_str =
        str::from_utf8(sheet_index).map_err(|e| format!("Failed to parse sheet index: {}", e))?;
    let sheet_name_str =
        str::from_utf8(sheet_name).map_err(|e| format!("Failed to parse sheet name: {}", e))?;
    let parse_alignment = parse_arg::<bool>(parse_alignment, "parse_alignment")?;
    let parse_border = parse_arg::<bool>(parse_border, "parse_border")?;
    let parse_bg_color = parse_arg::<bool>(parse_bg_color, "parse_bg_color")?;
    let parse_font_style = parse_arg::<bool>(parse_font_style, "parse_font_style")?;
    let columns_str =
        str::from_utf8(columns).map_err(|e| format!("Failed to parse columns: {}", e))?;
    let row_range_str =
        str::from_utf8(row_range).map_err(|e| format!("Failed to parse row_range: {}", e))?;
    let skip_hidden = parse_arg::<bool>(skip_hidden, "skip_hidden")?;

    // Parse row range (format: "start,end" or empty for all rows)
    let (row_start, row_end) = parse_row_range(row_range_str)?;

    // Parse columns if provided
    let selected_columns = if columns_str.is_empty() {
        None
    } else {
        Some(parse_columns(columns_str)?)
    };

    // Read Excel file
    let file = Cursor::new(bytes);
    let book: Spreadsheet = reader::xlsx::read_reader(file, true)
        .map_err(|e| format!("Failed to read Excel file: {}", e))?;

    let worksheet = if !sheet_name_str.is_empty() {
        book.get_sheet_by_name(sheet_name_str)
            .ok_or_else(|| format!("Failed to get worksheet by name: {}", sheet_name_str))?
    } else {
        let index = sheet_index_str
            .parse::<usize>()
            .map_err(|_| format!("Invalid sheet index: {}", sheet_index_str))?;
        book.get_sheet(&index)
            .ok_or_else(|| format!("Failed to get worksheet by index: {}", index))?
    };

    // Build table data
    let table_data = build_table_data(
        worksheet,
        &book,
        parse_alignment,
        parse_border,
        parse_bg_color,
        parse_font_style,
        selected_columns.as_ref(),
        row_start,
        row_end,
        skip_hidden,
    )?;

    // Convert to TOML
    let toml_string =
        toml::to_string(&table_data).map_err(|e| format!("Failed to serialize to TOML: {}", e))?;

    Ok(toml_string)
}

// Helper function to parse arguments from byte arrays
fn parse_arg<T: std::str::FromStr>(arg: &[u8], arg_name: &str) -> Result<T, String>
where
    T::Err: std::fmt::Display,
{
    str::from_utf8(arg)
        .map_err(|e| format!("Failed to parse {}: {}", arg_name, e))?
        .parse()
        .map_err(|e| format!("Failed to parse {}: {}", arg_name, e))
}

// Parse row range specification like "2,50" into (Some(2), Some(50))
fn parse_row_range(row_range_str: &str) -> Result<(Option<u32>, Option<u32>), String> {
    if row_range_str.is_empty() {
        return Ok((None, None));
    }
    let parts: Vec<&str> = row_range_str.split(',').collect();
    if parts.len() != 2 {
        return Err(format!("Invalid row range format: '{}'. Expected 'start,end'.", row_range_str));
    }
    let start = parts[0].trim().parse::<u32>()
        .map_err(|e| format!("Invalid row range start: {}", e))?;
    let end = parts[1].trim().parse::<u32>()
        .map_err(|e| format!("Invalid row range end: {}", e))?;
    if start < 1 {
        return Err("Row range start must be >= 1".to_string());
    }
    if end < start {
        return Err(format!("Row range end ({}) must be >= start ({})", end, start));
    }
    Ok((Some(start), Some(end)))
}

// Parse columns specification like "A,C,F" into column numbers
fn parse_columns(columns_str: &str) -> Result<Vec<u32>, String> {
    let mut columns = Vec::new();
    for col in columns_str.split(',') {
        let col = col.trim();
        if col.is_empty() {
            continue;
        }
        let col_num = column_name_to_number(col)?;
        columns.push(col_num);
    }
    Ok(columns)
}

// Convert Excel column name (A, B, AA, etc.) to column number (1, 2, 27, etc.)
fn column_name_to_number(name: &str) -> Result<u32, String> {
    let mut result: u32 = 0;
    for c in name.chars() {
        if !c.is_ascii_alphabetic() {
            return Err(format!("Invalid column name: {}", name));
        }
        let c = c.to_ascii_uppercase();
        result = result * 26 + (c as u32 - 'A' as u32 + 1);
    }
    if result == 0 {
        return Err(format!("Invalid column name: {}", name));
    }
    Ok(result)
}

// Function to build the table data structure
fn build_table_data(
    worksheet: &umya_spreadsheet::Worksheet,
    book: &Spreadsheet,
    parse_alignment: bool,
    parse_border: bool,
    parse_bg_color: bool,
    parse_font_style: bool,
    selected_columns: Option<&Vec<u32>>,
    row_start: Option<u32>,
    row_end: Option<u32>,
    skip_hidden: bool,
) -> Result<TableData, String> {
    let (max_col, max_row) = get_table_dimensions(worksheet)?;

    // Determine effective row range
    let effective_row_start = row_start.unwrap_or(1);
    let effective_row_end = row_end.unwrap_or(max_row).min(max_row);

    // Collect hidden rows and columns
    let hidden_rows = if skip_hidden {
        get_hidden_rows(worksheet, effective_row_end)
    } else {
        std::collections::HashSet::new()
    };
    let hidden_cols = if skip_hidden {
        get_hidden_columns(worksheet, max_col)
    } else {
        std::collections::HashSet::new()
    };

    // Filter columns if specified, also excluding hidden columns
    let (effective_max_col, column_mapping) = if let Some(cols) = selected_columns {
        let filtered: Vec<u32> = if skip_hidden {
            cols.iter().copied().filter(|c| !hidden_cols.contains(c)).collect()
        } else {
            cols.clone()
        };
        (filtered.len() as u32, Some(filtered))
    } else if skip_hidden && !hidden_cols.is_empty() {
        let visible_cols: Vec<u32> = (1..=max_col).filter(|c| !hidden_cols.contains(c)).collect();
        (visible_cols.len() as u32, Some(visible_cols))
    } else {
        (max_col, None)
    };

    // Count visible rows for dimensions
    let visible_row_count = (effective_row_start..=effective_row_end)
        .filter(|r| !hidden_rows.contains(r))
        .count() as u32;

    let mut table_data = TableData {
        dimensions: TableDimensions {
            columns: Vec::new(),
            rows: Vec::new(),
            max_columns: Some(effective_max_col),
            max_rows: Some(visible_row_count),
        },
        rows: Vec::new(),
        merged_cells: Vec::new(),
    };

    // Process table dimensions
    let properties = worksheet.get_sheet_format_properties();
    table_data.dimensions.columns = get_column_widths(
        worksheet,
        max_col,
        *properties.get_default_column_width(),
        column_mapping.as_ref(),
    );

    // Get row heights only for visible rows in range
    let all_row_heights = get_row_heights(worksheet, effective_row_end, *properties.get_default_row_height());
    table_data.dimensions.rows = (effective_row_start..=effective_row_end)
        .filter(|r| !hidden_rows.contains(r))
        .map(|r| all_row_heights[(r - 1) as usize])
        .collect();

    // Process merged cells (only those within our row range and not hidden)
    for merge_cell in worksheet.get_merge_cells() {
        let range = merge_cell.get_range().to_string();
        let (start, end) = parse_merge_range(&range);
        let (start_col, start_row) = parse_cell_reference(&start);
        let (end_col, end_row) = parse_cell_reference(&end);

        // Skip merged cells entirely outside our range or in hidden rows/cols
        if end_row < effective_row_start || start_row > effective_row_end {
            continue;
        }
        if skip_hidden && hidden_cols.contains(&start_col) {
            continue;
        }

        table_data.merged_cells.push(MergedCell {
            range,
            start: Position {
                row: start_row,
                column: start_col,
            },
            end: Position {
                row: end_row,
                column: end_col,
            },
        });
    }

    // Process row data
    process_rows(
        worksheet,
        book,
        &mut table_data,
        effective_row_start,
        effective_row_end,
        max_col,
        parse_alignment,
        parse_border,
        parse_bg_color,
        parse_font_style,
        selected_columns,
        &column_mapping,
        &hidden_rows,
    )?;

    Ok(table_data)
}

// Process rows and cells
fn process_rows(
    worksheet: &umya_spreadsheet::Worksheet,
    book: &Spreadsheet,
    table_data: &mut TableData,
    row_start: u32,
    row_end: u32,
    max_col: u32,
    parse_alignment: bool,
    parse_border: bool,
    parse_bg_color: bool,
    parse_font_style: bool,
    _selected_columns: Option<&Vec<u32>>,
    column_mapping: &Option<Vec<u32>>,
    hidden_rows: &std::collections::HashSet<u32>,
) -> Result<(), String> {
    let mut new_row_num: u32 = 0;
    for row_num in row_start..=row_end {
        // Skip hidden rows
        if hidden_rows.contains(&row_num) {
            continue;
        }
        new_row_num += 1;
        let row = worksheet.get_collection_by_row(&row_num);
        let mut row_data = RowData {
            row_number: new_row_num,
            cells: Vec::new(),
        };

        // Map to store cells by column
        let mut col_cell_map: Vec<Option<&Cell>> = vec![None; max_col as usize];
        for cell in row {
            let (col_num, _) = parse_cell_reference(&cell.get_coordinate().to_string());
            col_cell_map[(col_num - 1) as usize] = Some(cell);
        }

        // Process columns based on mapping
        if let Some(mapping) = column_mapping {
            // Selected columns mode: map to new column indices
            for (new_col_idx, &orig_col_num) in mapping.iter().enumerate() {
                let new_col_num = (new_col_idx + 1) as u32;

                // Check if it's a merged cell
                let is_merged = is_merged_cell(table_data, row_num, orig_col_num);

                if !is_merged {
                    if let Some(Some(cell)) = col_cell_map.get((orig_col_num - 1) as usize) {
                        let cell_style = create_cell_style(
                            cell,
                            book,
                            parse_alignment,
                            parse_border,
                            parse_bg_color,
                            parse_font_style,
                        );

                        row_data.cells.push(CellData {
                            data_type: cell_type(cell)?,
                            format: cell_format_code(cell)?,
                            value: cell_value(cell)?,
                            column: new_col_num,
                            style: cell_style,
                        });
                    } else {
                        // Empty cell for selected column
                        row_data.cells.push(CellData {
                            data_type: "str".to_string(),
                            format: "General".to_string(),
                            value: "".to_string(),
                            column: new_col_num,
                            style: None,
                        });
                    }
                }
            }
        } else {
            // Normal mode: process all columns
            for col_num in 1..=max_col {
                // Check if it's a merged cell
                let is_merged = is_merged_cell(table_data, row_num, col_num);

                if !is_merged {
                    if let Some(Some(cell)) = col_cell_map.get((col_num - 1) as usize) {
                        let cell_style = create_cell_style(
                            cell,
                            book,
                            parse_alignment,
                            parse_border,
                            parse_bg_color,
                            parse_font_style,
                        );

                        row_data.cells.push(CellData {
                            data_type: cell_type(cell)?,
                            format: cell_format_code(cell)?,
                            value: cell_value(cell)?,
                            column: col_num,
                            style: cell_style,
                        });
                    }
                }
            }
        }

        if !row_data.cells.is_empty() {
            table_data.rows.push(row_data);
        }
    }
    Ok(())
}

// Check if cell is part of a merged range (except the top-left cell)
fn is_merged_cell(table_data: &TableData, row_num: u32, col_num: u32) -> bool {
    table_data.merged_cells.iter().any(|mc| {
        row_num >= mc.start.row
            && row_num <= mc.end.row
            && col_num >= mc.start.column
            && col_num <= mc.end.column
            && !(row_num == mc.start.row && col_num == mc.start.column)
    })
}

// Create cell style based on parsing flags
fn create_cell_style(
    cell: &Cell,
    book: &Spreadsheet,
    parse_alignment: bool,
    parse_border: bool,
    parse_bg_color: bool,
    parse_font_style: bool,
) -> Option<CellStyle> {
    if parse_alignment || parse_border || parse_bg_color || parse_font_style {
        Some(CellStyle {
            alignment: if parse_alignment {
                get_cell_alignment(cell)
            } else {
                None
            },
            border: if parse_border {
                get_cell_border(cell)
            } else {
                None
            },
            color: if parse_bg_color {
                get_cell_bg_color(cell, book)
            } else {
                None
            },
            font: if parse_font_style {
                get_cell_font_style(cell, book)
            } else {
                None
            },
        })
    } else {
        None
    }
}
