#import "numfmt.typ": format, format-color

#let p = plugin("rexllent.wasm")

// RGB color conversion
#let to-rgb(color) = {
  if color == none { return none }
  rgb(color)
}

// Size conversion
#let to-size(value, unit) = {
  if value == none or value == 0.0 { return auto }
  eval(str(value) + unit)
}

// Apply text styling
#let apply-text-style(content, font) = {
  if font == none { return content }

  let text_args = (:)
  if font.bold { text_args.insert("weight", "bold") }
  if font.italic { text_args.insert("style", "italic") }
  if font.size != none { text_args.insert("size", to-size(font.size, "pt")) }
  if font.color != none { text_args.insert("fill", to-rgb(font.color)) }

  let styled = text(..text_args)[#content]

  if font.underline { styled = underline[#styled] }
  if font.strike { styled = strike[#styled] }

  return styled
}

// Process cell alignment
#let process-alignment(alignment) = {
  if alignment == none { return none }

  let align = ()
  if alignment.horizontal != "default" {
    align.push(alignment.horizontal)
  }
  if alignment.vertical != "default" {
    let v_align = if alignment.vertical == "center" { "horizon" } else { alignment.vertical }
    align.push(v_align)
  }

  if align.len() > 0 {
    return eval(align.join("+"))
  }
  return none
}

// Helper: create cell content and style args
#let create_cell_content(cell, formatted-cell, eval-as-markup: false) = {
  let content = if (
    formatted-cell and cell.format != "General" and cell.data_type == "n"
  ) {
    let formatted = format(
      cell.format,
      cell.value,
    )

    let color = format-color(cell.format, cell.value)
    text(..if color != none { (fill: color) }, formatted)
  } else if eval-as-markup {
    eval(cell.value, mode: "markup")
  } else {
    cell.value
  }

  // should produce content first, otherwise the eval-as-markup won't work
  if not cell.keys().contains("style") or cell.style == none {
    return ({}, content)
  }

  let style = cell.style
  let cell_args = (:)

  if style.keys().contains("font") and style.font != none {
    content = apply-text-style(content, style.font)
  }

  if style.keys().contains("alignment") {
    let align = process-alignment(style.alignment)
    if align != none {
      cell_args.insert("align", align)
    }
  }

  if style.keys().contains("border") and style.border != none {
    let stroke_args = (:)
    for (border, value) in style.border {
      if value == false {
        stroke_args.insert(border, none)
      }
    }
    if stroke_args.len() > 0 {
      cell_args.insert("stroke", stroke_args)
    }
  }

  if style.keys().contains("color") {
    let fill = to-rgb(style.color)
    if fill != none {
      cell_args.insert("fill", fill)
    }
  }

  return (cell_args, content)
}

#let parse_excel_table(
  data,
  prepend-elems: (),
  parse-header: false,
  parse-table-style: true,
  parse-stroke: true,
  parse-formatted-cell: false,
  eval-as-markup: false,
  cell-transform: none,
  ..args,
) = {
  let dims = data.dimensions

  let table_args = (:)

  if dims.columns != none and dims.rows != none {
    let columns = dims.columns.map(c => if c != 0.0 { eval(str(c * 0.1) + "in") } else { auto })
    let rows = dims.rows.map(r => if r != 0.0 { eval(str(r) + "pt") } else { auto })
    if parse-table-style {
      table_args.insert("columns", columns)
    } else {
      table_args.insert("columns", dims.max_columns)
    }
    if parse-table-style {
      table_args.insert("rows", rows)
    } else {
      table_args.insert("rows", dims.max_rows)
    }
  }
  // Build merged cells map
  let merged = (:)
  for mc in data.merged_cells {
    for r in range(mc.start.row, mc.end.row + 1) {
      for c in range(mc.start.column, mc.end.column + 1) {
        let key = str(r) + "," + str(c)
        merged.insert(
          key,
          (
            is_start: r == mc.start.row and c == mc.start.column,
            rowspan: mc.end.row - mc.start.row + 1,
            colspan: mc.end.column - mc.start.column + 1,
          ),
        )
      }
    }
  }

  // Process rows
  let cells = ()
  let header_cells = ()
  for row in data.rows {
    let cell_map = (:)
    for cell in row.cells {
      cell_map.insert(str(cell.column), cell)
    }

    for col in range(1, dims.max_columns + 1) {
      let pos_key = str(row.row_number) + "," + str(col)

      if merged.at(pos_key, default: none) != none {
        let merge_info = merged.at(pos_key)
        if merge_info.is_start {
          let cell = cell_map.at(str(col), default: none)
          if cell == none { continue }

          let cell_args = (
            rowspan: merge_info.rowspan,
            colspan: merge_info.colspan,
          )

          let (_cell_args, content) = create_cell_content(cell, parse-formatted-cell, eval-as-markup: eval-as-markup)
          // Apply cell-transform callback if provided
          if cell-transform != none {
            content = (cell-transform)(row.row_number, col, content)
          }
          cell_args += _cell_args
          if row.row_number == 1 and parse-header {
            header_cells.push(table.cell(..cell_args)[#content])
          } else {
            cells.push(table.cell(..cell_args)[#content])
          }
        }
        continue
      }

      let cell = cell_map.at(str(col), default: none)
      if cell != none {
        let (_cell_args, content) = create_cell_content(cell, parse-formatted-cell, eval-as-markup: eval-as-markup)
        // Apply cell-transform callback if provided
        if cell-transform != none {
          content = (cell-transform)(row.row_number, col, content)
        }
        if row.row_number == 1 and parse-header {
          header_cells.push(table.cell(.._cell_args)[#content])
        } else {
          cells.push(table.cell(.._cell_args)[#content])
        }
      } else {
        if parse-stroke {
          if row.row_number == 1 and parse-header {
            header_cells.push(table.cell(stroke: none)[#none])
          } else { cells.push(table.cell(stroke: none)[#none]) }
        } else {
          if row.row_number == 1 and parse-header {
            header_cells.push([])
          } else { cells.push([]) }
        }
      }
    }
  }
  if type(prepend-elems) != array {
    prepend-elems = (prepend-elems,)
  }
  if parse-header {
    table(..table_args, ..prepend-elems, table.header(..header_cells), ..cells, ..args)
  } else {
    table(..table_args, ..prepend-elems, ..cells, ..args)
  }
}

/// Returns an array of sheet names from the xlsx file.
/// NOTE: Requires rebuilt WASM with get_sheets support.
///
/// - xlsx (bytes): Pass the xlsx file content by `read("path/to/file.xlsx", encoding: none)`.
/// -> array
#let xlsx-sheets(xlsx) = {
  let data = p.get_sheets(xlsx)
  let parsed = if sys.version < version(0, 13, 0) {
    toml.decode(data)
  } else {
    toml(data)
  }
  parsed.sheets
}

/// Parse the xlsx file content and return the table.
///
/// - xlsx (bytes): Pass the xlsx file content by `read("path/to/file.xlsx", encoding: none)`.
/// - prepend-elems (array): Arguments to be prepended to the table.
/// - sheet-index (integer): The index of the sheet to be parsed.
/// - sheet-name (string): The name of the sheet to be parsed (alternative to sheet-index).
/// - selected-cols (string): Comma-separated list of columns to include (e.g., "A,C,F").
/// - row-range (array): A tuple of (start, end) row numbers to include (1-based, inclusive). Filtering is done on the Typst side.
/// - skip-hidden (boolean): Whether to skip hidden rows and columns. Default is `false`. Requires rebuilt WASM.
/// - cell-transform (function): A callback `(row, col, content) => content` to transform cell content.
/// - parse-table-style (boolean): Whether to parse the table style(like column width and row height).
/// - parse-alignment (boolean): Whether to parse the cell alignment.
/// - parse-stroke (boolean): Whether to parse the cell border.
/// - parse-fill (boolean): Whether to parse the cell fill color.
/// - parse-font (boolean): Whether to parse the cell font style.
/// - parse-header (boolean): Whether to parse the header row.
/// - append-args (arguments): Other arguments for the table.
/// -> table
#let xlsx-parser(
  xlsx,
  prepend-elems: (),
  sheet-index: 0,
  sheet-name: none,
  selected-cols: none,
  row-range: none,
  skip-hidden: false,
  cell-transform: none,
  parse-table-style: true,
  parse-alignment: true,
  parse-stroke: true,
  parse-fill: true,
  parse-font: true,
  parse-header: false,
  parse-formatted-cell: false,
  eval-as-markup: false,
  locale: none,
  ..append-args,
) = {
  // Convert columns to string if it's an array
  let columns_str = if type(selected-cols) == array {
    selected-cols.map(str).join(",")
  } else if selected-cols != none {
    str(selected-cols)
  } else {
    ""
  }

  // Call WASM with the original 8-argument signature (compatible with current binary).
  // row-range and cell-transform are handled on the Typst side below.
  // skip-hidden requires a rebuilt WASM — pass extra args only when WASM supports them.
  let data = p.to_typst(
    xlsx,
    bytes(str(sheet-index)),
    bytes(if sheet-name != none { sheet-name } else { "" }),
    bytes(if parse-alignment { "true" } else { "false" }),
    bytes(if parse-stroke { "true" } else { "false" }),
    bytes(if parse-fill { "true" } else { "false" }),
    bytes(if parse-font { "true" } else { "false" }),
    bytes(columns_str),
  )

  let parsed = if sys.version < version(0, 13, 0) {
    toml.decode(data)
  } else {
    toml(data)
  }

  // Typst-side row-range filtering: trim rows outside the requested range
  if row-range != none {
    let r-start = row-range.at(0)
    let r-end = row-range.at(1)
    let filtered-rows = parsed.rows.filter(row => row.row_number >= r-start and row.row_number <= r-end)
    // Re-number rows starting from 1
    let new-rows = ()
    let i = 0
    for row in filtered-rows {
      i += 1
      new-rows.push((row_number: i, cells: row.cells))
    }
    let visible-count = new-rows.len()
    // Trim dimension arrays to match
    let new-row-heights = if parsed.dimensions.rows != none {
      parsed.dimensions.rows.slice(r-start - 1, calc.min(r-end, parsed.dimensions.rows.len()))
    } else { none }
    parsed = (
      dimensions: (
        columns: parsed.dimensions.columns,
        rows: new-row-heights,
        max_columns: parsed.dimensions.max_columns,
        max_rows: visible-count,
      ),
      rows: new-rows,
      merged_cells: parsed.merged_cells.filter(mc =>
        mc.end.row >= r-start and mc.start.row <= r-end
      ),
    )
  }

  parse_excel_table(
    parsed,
    prepend-elems: prepend-elems,
    parse-header: parse-header,
    parse-table-style: parse-table-style,
    parse-stroke: parse-stroke,
    parse-formatted-cell: parse-formatted-cell,
    eval-as-markup: eval-as-markup,
    cell-transform: cell-transform,
    ..append-args,
  )
}

/// Parse table pre-parsed by spreet and return the table. Styles in the table will be ignored but the cell content will be kept. Extra arguments can be passed to the table.
///
/// - dict (dictionary): spreet parsed table.
/// - sheet-index (integer): The index of the sheet to be parsed.
/// - sheet-name (string): The name of the sheet to be parsed (alternative to sheet-index).
/// - args (arguments): Other arguments for the table.
/// ->
#let spreet-parser(
  dict,
  sheet-index: 0,
  sheet-name: none,
  ..args,
) = {
  let sheets = dict.keys()
  let sheet_index = if sheet-name != none {
    sheets.position(s => s == sheet-name)
  } else {
    sheet-index
  }
  let cells = dict.at(sheets.at(sheet_index))
  let columns = cells.first().len()
  table(
    columns: columns,
    ..args,
    ..cells.flatten().map(cell => table.cell()[#cell])
  )
}
