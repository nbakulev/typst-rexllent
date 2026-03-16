#set page(width: auto, height: auto, margin: 1em)

#import "/src/lib.typ": xlsx-parser, xlsx-sheets

// === Basic usage: full table with Excel formatting ===
#xlsx-parser(read("test.xlsx", encoding: none))

#pagebreak()

// === Without table style (column width / row height) ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-table-style: false,
)


#pagebreak()

// === Without alignment ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-alignment: false,
)


#pagebreak()

// === Without stroke ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-stroke: false,
)


#pagebreak()

// === Without fill ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-fill: false,
)


#pagebreak()

// === Without font styling ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-font: false,
)

#pagebreak()

// === Custom style: disable all Excel styles, apply your own ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-table-style: false,
  parse-alignment: false,
  parse-stroke: false,
  parse-fill: false,
  parse-font: false,
  // args below will be passed to the table
  fill: black,
  stroke: 4pt + white,
)

#pagebreak()

// === Three-line table style with header ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-header: true,
  parse-stroke: false,
  stroke: (_, y) => {
    if y == 0 {
      return (top: black, bottom: black)
    }
  },
  table.hline(),
)

#pagebreak()

// === NEW: List all sheet names ===
#let data = read("test.xlsx", encoding: none)
#let sheet-names = xlsx-sheets(data)
Sheet names: #sheet-names.join(", ")

#pagebreak()

// === NEW: Row range — only rows 1 to 3 ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  row-range: (1, 3),
  parse-table-style: false,
)

#pagebreak()

// === NEW: Skip hidden rows and columns ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  skip-hidden: true,
)

#pagebreak()

// === NEW: Cell transform callback ===
#xlsx-parser(
  read("test.xlsx", encoding: none),
  parse-table-style: false,
  cell-transform: (row, col, content) => {
    if row == 1 { strong(content) }
    else { content }
  },
)

#pagebreak()

// === NEW: Multi-sheet rendering ===
#let file = read("test.xlsx", encoding: none)
#for name in xlsx-sheets(file) {
  heading(level: 2, name)
  xlsx-parser(file, sheet-name: name, parse-table-style: false)
}
