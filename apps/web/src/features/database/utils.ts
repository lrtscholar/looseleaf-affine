import type * as React from "react"
import type {
  DatabaseModel,
  DatabaseRowGroup,
  DbCellValue,
  DbColumn,
  DbColumnType,
  DbFilter,
  DbRow,
  DbSort,
  DbView,
  DbViewKind,
  FilterMethod,
  FilterValue,
  NumberFormat,
  SelectOption,
  SortDirection,
} from "@/api/types"
import type { StickyColor } from "@/components/ui/sticky-note"
import type {
  ColumnTypeMeta,
  CurrencyOption,
  DbColumnKind,
  FilterOperatorMeta,
  NumberSummaryMode,
  ViewKindMeta,
} from "./types"

// -----------------------------------------------------------------------------
// IDs & Colors (Looseleaf Stationery Palette)
// -----------------------------------------------------------------------------

export function createLocalId(prefix = "id"): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID()
  }
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 9)}`
}

export interface SelectColorSwatch {
  id: string
  label: string
  cssVar: string
  hexFallback: string
  sticky: StickyColor
}

export const SELECT_COLOR_PALETTE: readonly SelectColorSwatch[] = [
  { id: "sky", label: "Sky", cssVar: "var(--ll-sky)", hexFallback: "#4aa8e8", sticky: "blue" },
  { id: "grass", label: "Grass", cssVar: "var(--ll-grass)", hexFallback: "#5db85c", sticky: "green" },
  { id: "tangerine", label: "Tangerine", cssVar: "var(--ll-tangerine)", hexFallback: "#f59a2f", sticky: "orange" },
  { id: "tomato", label: "Tomato", cssVar: "var(--ll-tomato)", hexFallback: "#e8483a", sticky: "pink" },
  { id: "lemon", label: "Lemon", cssVar: "var(--ll-lemon)", hexFallback: "#fbd63a", sticky: "yellow" },
  { id: "teal", label: "Teal", cssVar: "var(--ll-teal)", hexFallback: "#2fb1a3", sticky: "blue" },
  { id: "grape", label: "Grape", cssVar: "var(--ll-grape)", hexFallback: "#8f6fd6", sticky: "pink" },
  { id: "bubblegum", label: "Bubblegum", cssVar: "var(--ll-bubblegum)", hexFallback: "#f38bb8", sticky: "pink" },
  { id: "pencil", label: "Graphite", cssVar: "var(--ll-pencil-mark)", hexFallback: "#8e887f", sticky: "yellow" },
] as const

const NAMED_COLORS: Record<string, string> = {
  sky: "var(--ll-sky)",
  grass: "var(--ll-grass)",
  tangerine: "var(--ll-tangerine)",
  tomato: "var(--ll-tomato)",
  lemon: "var(--ll-lemon)",
  teal: "var(--ll-teal)",
  grape: "var(--ll-grape)",
  bubblegum: "var(--ll-bubblegum)",
  pencil: "var(--ll-pencil-mark)",
  marker: "var(--ll-marker)",
  hi: "var(--ll-hi)",
  green: "var(--ll-green)",
  red: "var(--ll-red)",
  blue: "var(--ll-ink-you)",
}

export function resolveOptionColor(color: string | undefined | null): string {
  if (!color || !color.trim()) return "var(--ll-pencil-mark)"
  const trimmed = color.trim()
  const lower = trimmed.toLowerCase()
  if (NAMED_COLORS[lower]) return NAMED_COLORS[lower]
  return trimmed
}

export function optionChipStyle(color: string | undefined | null): React.CSSProperties {
  const resolved = resolveOptionColor(color)
  return {
    backgroundColor: `color-mix(in srgb, ${resolved} 22%, var(--ll-paper))`,
    borderColor: `color-mix(in srgb, ${resolved} 62%, var(--ll-ink))`,
    color: "var(--ll-ink)",
  }
}

export function stickyColorForOption(color: string | undefined | null, index = 0): StickyColor {
  const lower = (color ?? "").trim().toLowerCase()
  const byName = SELECT_COLOR_PALETTE.find((s) => s.id === lower)
  if (byName) return byName.sticky
  if (lower.includes("3b7a4b") || lower.includes("green")) return "green"
  if (lower.includes("2c4f9e") || lower.includes("blue")) return "blue"
  if (lower.includes("c2412d") || lower.includes("red") || lower.includes("pink")) return "pink"
  if (lower.includes("df6b3c") || lower.includes("orange")) return "orange"
  const cycle: readonly StickyColor[] = ["yellow", "blue", "green", "orange", "pink"]
  return cycle[index % cycle.length]
}

export function pickNextOptionColor(existingCount: number): string {
  return SELECT_COLOR_PALETTE[existingCount % SELECT_COLOR_PALETTE.length].id
}

// -----------------------------------------------------------------------------
// Column & View Metadata (Strictly Verified IconNames)
// -----------------------------------------------------------------------------

export const DEFAULT_STATUS_OPTIONS: SelectOption[] = [
  { id: "todo", label: "To Do", color: "pencil" },
  { id: "in-progress", label: "In Progress", color: "sky" },
  { id: "done", label: "Done", color: "grass" },
]

export const COLUMN_TYPE_LIST: readonly ColumnTypeMeta[] = [
  {
    type: "title",
    label: "Title",
    description: "Primary record title & doc link",
    icon: "file-text",
    defaultName: "Title",
    defaultWidth: 240,
    createDefaultType: () => ({ type: "title" }),
  },
  {
    type: "text",
    label: "Text",
    description: "Plain notes or short descriptions",
    icon: "pencil",
    defaultName: "Notes",
    defaultWidth: 190,
    createDefaultType: () => ({ type: "text" }),
  },
  {
    type: "number",
    label: "Number",
    description: "Plain, percent, or currency values",
    icon: "calculator",
    defaultName: "Amount",
    defaultWidth: 130,
    createDefaultType: () => ({ type: "number", format: { type: "plain" } }),
  },
  {
    type: "select",
    label: "Select",
    description: "Single colored choice tag",
    icon: "circle-dot",
    defaultName: "Status",
    defaultWidth: 150,
    createDefaultType: () => ({
      type: "select",
      options: DEFAULT_STATUS_OPTIONS.map((o) => ({ ...o })),
    }),
  },
  {
    type: "multiSelect",
    label: "Multi-Select",
    description: "Multiple colored category tags",
    icon: "tag",
    defaultName: "Tags",
    defaultWidth: 190,
    createDefaultType: () => ({
      type: "multiSelect",
      options: [
        { id: "design", label: "Design", color: "grape" },
        { id: "engineering", label: "Engineering", color: "sky" },
        { id: "research", label: "Research", color: "teal" },
      ],
    }),
  },
  {
    type: "checkbox",
    label: "Checkbox",
    description: "Hand-drawn checkmark toggle",
    icon: "square-check",
    defaultName: "Done",
    defaultWidth: 96,
    createDefaultType: () => ({ type: "checkbox" }),
  },
  {
    type: "date",
    label: "Date",
    description: "Calendar date or date range",
    icon: "calendar",
    defaultName: "Due Date",
    defaultWidth: 150,
    createDefaultType: () => ({ type: "date" }),
  },
  {
    type: "progress",
    label: "Progress",
    description: "Interactive 0-100% completion bar",
    icon: "trending-up",
    defaultName: "Progress",
    defaultWidth: 165,
    createDefaultType: () => ({ type: "progress" }),
  },
  {
    type: "link",
    label: "Link",
    description: "External URL with optional label",
    icon: "link",
    defaultName: "Link",
    defaultWidth: 190,
    createDefaultType: () => ({ type: "link" }),
  },
  {
    type: "createdTime",
    label: "Created Time",
    description: "Automatic row creation timestamp",
    icon: "clock",
    defaultName: "Created",
    defaultWidth: 155,
    createDefaultType: () => ({ type: "createdTime" }),
  },
  {
    type: "updatedTime",
    label: "Updated Time",
    description: "Automatic last-edited timestamp",
    icon: "rotate-ccw-clock",
    defaultName: "Updated",
    defaultWidth: 155,
    createDefaultType: () => ({ type: "updatedTime" }),
  },
  {
    type: "image",
    label: "Image",
    description: "Local image attachment & thumbnail",
    icon: "image",
    defaultName: "Cover",
    defaultWidth: 140,
    createDefaultType: () => ({ type: "image" }),
  },
] as const

export const COLUMN_TYPE_MAP: Record<DbColumnKind, ColumnTypeMeta> = COLUMN_TYPE_LIST.reduce(
  (acc, item) => {
    acc[item.type] = item
    return acc
  },
  {} as Record<DbColumnKind, ColumnTypeMeta>,
)

export const VIEW_KIND_LIST: readonly ViewKindMeta[] = [
  { kind: "table", label: "Table", defaultName: "Table", icon: "table" },
  { kind: "kanban", label: "Kanban", defaultName: "Board", icon: "layout-dashboard" },
  { kind: "calendar", label: "Calendar", defaultName: "Calendar", icon: "calendar-days" },
  { kind: "gallery", label: "Gallery", defaultName: "Gallery", icon: "layout-grid" },
  { kind: "list", label: "List", defaultName: "List", icon: "list" },
] as const

export const VIEW_KIND_MAP: Record<DbViewKind, ViewKindMeta> = VIEW_KIND_LIST.reduce(
  (acc, item) => {
    acc[item.kind] = item
    return acc
  },
  {} as Record<DbViewKind, ViewKindMeta>,
)

export const CURRENCY_OPTIONS: readonly CurrencyOption[] = [
  { code: "USD", symbol: "$", label: "USD ($)" },
  { code: "EUR", symbol: "€", label: "EUR (€)" },
  { code: "GBP", symbol: "£", label: "GBP (£)" },
  { code: "JPY", symbol: "¥", label: "JPY (¥)" },
  { code: "ILS", symbol: "₪", label: "ILS (₪)" },
  { code: "CAD", symbol: "CA$", label: "CAD (CA$)" },
  { code: "AUD", symbol: "A$", label: "AUD (A$)" },
  { code: "CHF", symbol: "CHF", label: "CHF" },
  { code: "CNY", symbol: "¥", label: "CNY (¥)" },
  { code: "INR", symbol: "₹", label: "INR (₹)" },
] as const

const CURRENCY_SYMBOLS: Record<string, string> = CURRENCY_OPTIONS.reduce(
  (acc, c) => {
    acc[c.code] = c.symbol
    return acc
  },
  {} as Record<string, string>,
)

// -----------------------------------------------------------------------------
// Formatting Helpers
// -----------------------------------------------------------------------------

export function formatNumberValue(value: number, format: NumberFormat): string {
  if (!Number.isFinite(value)) return ""
  const isInt = Math.abs(value - Math.trunc(value)) < 1e-9

  if (format.type === "percent") {
    const formatted = isInt
      ? value.toLocaleString(undefined, { maximumFractionDigits: 0 })
      : value.toLocaleString(undefined, { minimumFractionDigits: 1, maximumFractionDigits: 2 })
    return `${formatted}%`
  }

  if (format.type === "currency") {
    const code = (format.code || "USD").toUpperCase()
    const sym = CURRENCY_SYMBOLS[code]
    const zeroDecimals = code === "JPY"
    const formatted = value.toLocaleString(undefined, {
      minimumFractionDigits: zeroDecimals ? 0 : 2,
      maximumFractionDigits: zeroDecimals ? 0 : 2,
    })
    if (sym) {
      return value < 0 ? `-${sym}${formatted.replace(/^-/, "")}` : `${sym}${formatted}`
    }
    return `${code} ${formatted}`
  }

  return isInt
    ? value.toLocaleString(undefined, { maximumFractionDigits: 0 })
    : value.toLocaleString(undefined, { maximumFractionDigits: 4 })
}

export function describeNumberFormat(format: NumberFormat): string {
  if (format.type === "plain") return "Plain"
  if (format.type === "percent") return "Percent (%)"
  const sym = CURRENCY_SYMBOLS[format.code.toUpperCase()]
  return sym ? `${format.code.toUpperCase()} (${sym})` : format.code.toUpperCase()
}

export function formatIsoTimestamp(iso: string): string {
  if (!iso) return ""
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  })
}

export function formatIsoDateShort(dateStr: string, includeTime = false): string {
  if (!dateStr) return ""
  const dateOnly = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr.trim())
  if (dateOnly && !includeTime) {
    const d = new Date(Number(dateOnly[1]), Number(dateOnly[2]) - 1, Number(dateOnly[3]))
    if (!Number.isNaN(d.getTime())) {
      return d.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" })
    }
  }
  const d = new Date(dateStr)
  if (Number.isNaN(d.getTime())) return dateStr
  return includeTime
    ? d.toLocaleString(undefined, {
        month: "short",
        day: "numeric",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      })
    : d.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" })
}

export function toIsoDateKey(date: Date): string {
  const y = date.getFullYear()
  const m = String(date.getMonth() + 1).padStart(2, "0")
  const d = String(date.getDate()).padStart(2, "0")
  return `${y}-${m}-${d}`
}

export function extractDateKey(raw: string | undefined | null): string | null {
  if (!raw || !raw.trim()) return null
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(raw.trim())
  if (match) return match[1]
  const parsed = new Date(raw)
  if (Number.isNaN(parsed.getTime())) return null
  return toIsoDateKey(parsed)
}

export function sanitizeExternalUrl(raw: string): string | null {
  const trimmed = raw.trim()
  if (!trimmed) return null
  if (/^(javascript|data|vbscript):/i.test(trimmed)) return null
  if (/^https?:\/\//i.test(trimmed) || /^mailto:/i.test(trimmed)) return trimmed
  return `https://${trimmed}`
}

// -----------------------------------------------------------------------------
// Cell Extraction Helpers
// -----------------------------------------------------------------------------

export function getColumnOptions(column: DbColumn): SelectOption[] {
  if (column.columnType.type === "select" || column.columnType.type === "multiSelect") {
    return column.columnType.options
  }
  return []
}

export function findOptionByIdOrLabel(column: DbColumn, idOrLabel: string): SelectOption | undefined {
  const opts = getColumnOptions(column)
  const lower = idOrLabel.toLowerCase()
  return opts.find((o) => o.id === idOrLabel || o.label.toLowerCase() === lower)
}

export function getEffectiveCell(row: DbRow, column: DbColumn): DbCellValue {
  const raw = row.cells[column.id]
  if (!raw || raw.type === "empty") {
    if (column.columnType.type === "createdTime") {
      return { type: "timestamp", value: row.createdAt }
    }
    if (column.columnType.type === "updatedTime") {
      return { type: "timestamp", value: row.updatedAt }
    }
    return { type: "empty" }
  }
  return raw
}

export function getCellText(cell: DbCellValue | undefined): string {
  if (!cell || cell.type === "empty") return ""
  switch (cell.type) {
    case "text":
      return cell.value
    case "richText":
      return cell.value.map((s) => s.text).join("")
    case "number":
      return String(cell.value)
    case "progress":
      return `${cell.value}%`
    case "checkbox":
      return cell.value ? "true" : "false"
    case "select":
      return cell.value ?? ""
    case "multiSelect":
      return cell.value.join(", ")
    case "date":
      return cell.value.end ? `${cell.value.start} – ${cell.value.end}` : cell.value.start
    case "link":
      return cell.value.title || cell.value.url
    case "timestamp":
      return cell.value
    case "image":
      return cell.value.alt || cell.value.blobHash
  }
}

export function getTitleColumn(columns: DbColumn[]): DbColumn | undefined {
  return columns.find((c) => c.columnType.type === "title") ?? columns.find((c) => c.columnType.type === "text")
}

export function getRowTitle(row: DbRow, columns: DbColumn[]): string {
  const titleCol = getTitleColumn(columns)
  if (!titleCol) return "Untitled"
  const txt = getCellText(getEffectiveCell(row, titleCol)).trim()
  return txt || "Untitled"
}

export function getColumnSearchableText(cell: DbCellValue, column?: DbColumn): string {
  switch (cell.type) {
    case "empty":
      return ""
    case "text":
      return cell.value
    case "richText":
      return cell.value.map((s) => s.text).join("")
    case "number":
      return String(cell.value)
    case "select": {
      if (!cell.value) return ""
      const opt = column ? findOptionByIdOrLabel(column, cell.value) : undefined
      return opt ? `${cell.value} ${opt.label}` : cell.value
    }
    case "multiSelect":
      return cell.value
        .map((id) => {
          const opt = column ? findOptionByIdOrLabel(column, id) : undefined
          return opt ? `${id} ${opt.label}` : id
        })
        .join(" ")
    case "checkbox":
      return cell.value ? "true checked yes" : "false unchecked no"
    case "date":
      return cell.value.end ? `${cell.value.start} ${cell.value.end}` : cell.value.start
    case "progress":
      return `${cell.value}% ${cell.value}`
    case "link":
      return `${cell.value.title ?? ""} ${cell.value.url}`.trim()
    case "timestamp":
      return cell.value
    case "image":
      return `${cell.value.alt} ${cell.value.blobHash}`.trim()
  }
}

export function rowMatchesSearch(row: DbRow, columns: DbColumn[], searchText: string): boolean {
  const trimmed = searchText.trim()
  if (!trimmed) return true
  const tokens = trimmed.toLowerCase().split(/\s+/).filter(Boolean)
  if (tokens.length === 0) return true

  const parts: string[] = []
  const visited = new Set<string>()
  for (const col of columns) {
    visited.add(col.id)
    const text = getColumnSearchableText(getEffectiveCell(row, col), col)
    if (text) parts.push(text)
  }
  for (const [colId, cell] of Object.entries(row.cells)) {
    if (!visited.has(colId)) {
      const text = getColumnSearchableText(cell)
      if (text) parts.push(text)
    }
  }
  const haystack = parts.join(" ").toLowerCase()
  return tokens.every((tok) => haystack.includes(tok))
}

export function filterGroupsBySearch(
  groups: DatabaseRowGroup[],
  columns: DbColumn[],
  searchText: string,
): { groups: DatabaseRowGroup[]; totalRows: number } {
  if (!searchText.trim()) {
    const seen = new Set<string>()
    for (const g of groups) {
      for (const r of g.rows) seen.add(r.id)
    }
    return { groups, totalRows: seen.size }
  }
  const seen = new Set<string>()
  const nextGroups = groups.map((g) => {
    const rows = g.rows.filter((r) => rowMatchesSearch(r, columns, searchText))
    for (const r of rows) seen.add(r.id)
    return { ...g, rows }
  })
  return { groups: nextGroups, totalRows: seen.size }
}

// -----------------------------------------------------------------------------
// Filter Operator Metadata (All 29 la-query FilterMethods)
// -----------------------------------------------------------------------------

const TEXT_OPERATORS: readonly FilterOperatorMeta[] = [
  { method: "contains", label: "Contains", shortLabel: "contains", valueKind: "text" },
  { method: "notContains", label: "Does not contain", shortLabel: "doesn't contain", valueKind: "text" },
  { method: "is", label: "Is", shortLabel: "is", valueKind: "text" },
  { method: "isNot", label: "Is not", shortLabel: "is not", valueKind: "text" },
  { method: "startsWith", label: "Starts with", shortLabel: "starts with", valueKind: "text" },
  { method: "endsWith", label: "Ends with", shortLabel: "ends with", valueKind: "text" },
  { method: "isEmpty", label: "Is empty", shortLabel: "is empty", valueKind: "none" },
  { method: "isNotEmpty", label: "Is not empty", shortLabel: "is not empty", valueKind: "none" },
]

const NUMBER_OPERATORS: readonly FilterOperatorMeta[] = [
  { method: "eq", label: "=", shortLabel: "=", valueKind: "number" },
  { method: "neq", label: "≠", shortLabel: "≠", valueKind: "number" },
  { method: "gt", label: ">", shortLabel: ">", valueKind: "number" },
  { method: "gte", label: "≥", shortLabel: "≥", valueKind: "number" },
  { method: "lt", label: "<", shortLabel: "<", valueKind: "number" },
  { method: "lte", label: "≤", shortLabel: "≤", valueKind: "number" },
  { method: "isEmpty", label: "Is empty", shortLabel: "is empty", valueKind: "none" },
  { method: "isNotEmpty", label: "Is not empty", shortLabel: "is not empty", valueKind: "none" },
]

const SELECT_OPERATORS: readonly FilterOperatorMeta[] = [
  { method: "is", label: "Is", shortLabel: "is", valueKind: "select" },
  { method: "isNot", label: "Is not", shortLabel: "is not", valueKind: "select" },
  { method: "includeAnyOf", label: "Is any of", shortLabel: "is any of", valueKind: "multiSelect" },
  { method: "notIncludeAnyOf", label: "Is none of", shortLabel: "is none of", valueKind: "multiSelect" },
  { method: "isEmpty", label: "Is empty", shortLabel: "is empty", valueKind: "none" },
  { method: "isNotEmpty", label: "Is not empty", shortLabel: "is not empty", valueKind: "none" },
]

const MULTI_SELECT_OPERATORS: readonly FilterOperatorMeta[] = [
  { method: "includeAnyOf", label: "Contains any of", shortLabel: "contains any", valueKind: "multiSelect" },
  { method: "includeAll", label: "Contains all of", shortLabel: "contains all", valueKind: "multiSelect" },
  { method: "notIncludeAnyOf", label: "Does not contain any", shortLabel: "excludes any", valueKind: "multiSelect" },
  { method: "notIncludeAll", label: "Does not contain all", shortLabel: "excludes all", valueKind: "multiSelect" },
  { method: "isEmpty", label: "Is empty", shortLabel: "is empty", valueKind: "none" },
  { method: "isNotEmpty", label: "Is not empty", shortLabel: "is not empty", valueKind: "none" },
]

const CHECKBOX_OPERATORS: readonly FilterOperatorMeta[] = [
  { method: "is", label: "Is", shortLabel: "is", valueKind: "bool" },
  { method: "isNot", label: "Is not", shortLabel: "is not", valueKind: "bool" },
]

const DATE_OPERATORS: readonly FilterOperatorMeta[] = [
  { method: "is", label: "Is", shortLabel: "is", valueKind: "date" },
  { method: "before", label: "Before", shortLabel: "before", valueKind: "date" },
  { method: "after", label: "After", shortLabel: "after", valueKind: "date" },
  { method: "between", label: "Between", shortLabel: "between", valueKind: "dateRange" },
  { method: "thisWeek", label: "This week", shortLabel: "this week", valueKind: "none" },
  { method: "thisMonth", label: "This month", shortLabel: "this month", valueKind: "none" },
  { method: "thisQuarter", label: "This quarter", shortLabel: "this quarter", valueKind: "none" },
  { method: "thisYear", label: "This year", shortLabel: "this year", valueKind: "none" },
  { method: "last3Days", label: "Last 3 days", shortLabel: "last 3d", valueKind: "none" },
  { method: "last7Days", label: "Last 7 days", shortLabel: "last 7d", valueKind: "none" },
  { method: "last15Days", label: "Last 15 days", shortLabel: "last 15d", valueKind: "none" },
  { method: "last30Days", label: "Last 30 days", shortLabel: "last 30d", valueKind: "none" },
  { method: "isEmpty", label: "Is empty", shortLabel: "is empty", valueKind: "none" },
  { method: "isNotEmpty", label: "Is not empty", shortLabel: "is not empty", valueKind: "none" },
]

export function getFilterOperatorsForColumn(column: DbColumn): readonly FilterOperatorMeta[] {
  switch (column.columnType.type) {
    case "number":
    case "progress":
      return NUMBER_OPERATORS
    case "select":
      return SELECT_OPERATORS
    case "multiSelect":
      return MULTI_SELECT_OPERATORS
    case "checkbox":
      return CHECKBOX_OPERATORS
    case "date":
    case "createdTime":
    case "updatedTime":
      return DATE_OPERATORS
    default:
      return TEXT_OPERATORS
  }
}

export function getFilterOperatorMeta(column: DbColumn | undefined, method: FilterMethod): FilterOperatorMeta {
  const list = column ? getFilterOperatorsForColumn(column) : TEXT_OPERATORS
  return (
    list.find((o) => o.method === method) ?? {
      method,
      label: method,
      shortLabel: method,
      valueKind: method === "isEmpty" || method === "isNotEmpty" ? "none" : "text",
    }
  )
}

export function createDefaultFilterForColumn(column: DbColumn): DbFilter {
  const ops = getFilterOperatorsForColumn(column)
  const first = ops[0]
  switch (first.valueKind) {
    case "none":
      return { columnId: column.id, method: first.method, value: null }
    case "bool":
      return { columnId: column.id, method: first.method, value: { type: "bool", value: true } }
    case "number":
      return { columnId: column.id, method: first.method, value: { type: "number", value: 0 } }
    case "select": {
      const opt = getColumnOptions(column)[0]
      return {
        columnId: column.id,
        method: first.method,
        value: { type: "string", value: opt ? opt.id : "" },
      }
    }
    case "multiSelect": {
      const opt = getColumnOptions(column)[0]
      return {
        columnId: column.id,
        method: first.method,
        value: { type: "strings", value: opt ? [opt.id] : [] },
      }
    }
    case "date":
      return {
        columnId: column.id,
        method: first.method,
        value: { type: "date", value: toIsoDateKey(new Date()) },
      }
    case "dateRange": {
      const today = toIsoDateKey(new Date())
      return {
        columnId: column.id,
        method: first.method,
        value: { type: "dateRange", value: { start: today, end: today } },
      }
    }
    default:
      return { columnId: column.id, method: first.method, value: { type: "string", value: "" } }
  }
}

export function formatFilterChipLabel(filter: DbFilter, column: DbColumn | undefined): string {
  const colName = column?.name ?? "Column"
  const op = getFilterOperatorMeta(column, filter.method)
  if (op.valueKind === "none" || !filter.value) {
    return `${colName} ${op.shortLabel}`
  }
  const val = filter.value
  switch (val.type) {
    case "bool":
      return `${colName} ${op.shortLabel} ${val.value ? "Checked" : "Unchecked"}`
    case "number":
      return `${colName} ${op.shortLabel} ${val.value}`
    case "date":
      return `${colName} ${op.shortLabel} ${val.value}`
    case "dateRange":
      return `${colName} ${op.shortLabel} ${val.value.start} – ${val.value.end}`
    case "string": {
      const resolved = column ? findOptionByIdOrLabel(column, val.value)?.label ?? val.value : val.value
      return `${colName} ${op.shortLabel} "${resolved || "…"}"`
    }
    case "strings": {
      const resolved = val.value
        .map((id) => (column ? findOptionByIdOrLabel(column, id)?.label ?? id : id))
        .join(", ")
      return `${colName} ${op.shortLabel} [${resolved || "…"}]`
    }
  }
}

// -----------------------------------------------------------------------------
// Local View Evaluation (Mirrors Rust `la-query` for Instant Optimistic Render)
// -----------------------------------------------------------------------------

function parseDateMs(raw: string): number | null {
  if (!raw || !raw.trim()) return null
  const dateOnly = /^(\d{4})-(\d{2})-(\d{2})$/.exec(raw.trim())
  if (dateOnly) {
    return Date.UTC(Number(dateOnly[1]), Number(dateOnly[2]) - 1, Number(dateOnly[3]))
  }
  const t = Date.parse(raw)
  return Number.isNaN(t) ? null : t
}

function isCellEmpty(cell: DbCellValue): boolean {
  switch (cell.type) {
    case "empty":
      return true
    case "text":
      return cell.value.trim().length === 0
    case "richText":
      return cell.value.map((s) => s.text).join("").trim().length === 0
    case "select":
      return !cell.value || cell.value.trim().length === 0
    case "multiSelect":
      return cell.value.length === 0
    case "date":
      return cell.value.start.trim().length === 0
    case "link":
      return cell.value.url.trim().length === 0 && !(cell.value.title ?? "").trim()
    case "image":
      return cell.value.blobHash.trim().length === 0 && cell.value.alt.trim().length === 0
    case "number":
    case "checkbox":
    case "progress":
    case "timestamp":
      return false
  }
}

function matchesFilterLocally(
  row: DbRow,
  filter: DbFilter,
  colMap: Map<string, DbColumn>,
  firstDayOfWeek: number,
): boolean {
  const col = colMap.get(filter.columnId)
  const cell: DbCellValue = col
    ? getEffectiveCell(row, col)
    : row.cells[filter.columnId] ?? { type: "empty" }
  const val = filter.value
  const method = filter.method

  if (method === "isEmpty") return isCellEmpty(cell)
  if (method === "isNotEmpty") return !isCellEmpty(cell)

  const cellText = getColumnSearchableText(cell, col).toLowerCase()
  const cellNum =
    cell.type === "number"
      ? cell.value
      : cell.type === "progress"
        ? cell.value
        : cell.type === "text" && cell.value.trim() !== "" && !Number.isNaN(Number(cell.value))
          ? Number(cell.value)
          : null

  const cellDateKey =
    cell.type === "date"
      ? extractDateKey(cell.value.start)
      : cell.type === "timestamp"
        ? extractDateKey(cell.value)
        : cell.type === "text"
          ? extractDateKey(cell.value)
          : null

  const now = new Date()
  const todayUtc = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate())

  const rollingDays = (days: number): boolean => {
    if (!cellDateKey) return false
    const ms = parseDateMs(cellDateKey)
    if (ms === null) return false
    const cutoff = todayUtc - days * 86_400_000
    return ms <= todayUtc && ms > cutoff
  }

  switch (method) {
    case "last3Days":
      return rollingDays(3)
    case "last7Days":
      return rollingDays(7)
    case "last15Days":
      return rollingDays(15)
    case "last30Days":
      return rollingDays(30)
    case "thisWeek": {
      if (!cellDateKey) return false
      const ms = parseDateMs(cellDateKey)
      if (ms === null) return false
      const dow = now.getUTCDay()
      const offset = (dow - (firstDayOfWeek % 7) + 7) % 7
      const start = todayUtc - offset * 86_400_000
      const end = start + 6 * 86_400_000
      return ms >= start && ms <= end
    }
    case "thisMonth": {
      if (!cellDateKey) return false
      const [y, m] = cellDateKey.split("-").map(Number)
      return y === now.getUTCFullYear() && m === now.getUTCMonth() + 1
    }
    case "thisQuarter": {
      if (!cellDateKey) return false
      const [y, m] = cellDateKey.split("-").map(Number)
      return y === now.getUTCFullYear() && Math.floor((m - 1) / 3) === Math.floor(now.getUTCMonth() / 3)
    }
    case "thisYear": {
      if (!cellDateKey) return false
      const [y] = cellDateKey.split("-").map(Number)
      return y === now.getUTCFullYear()
    }
    case "after": {
      const target = val && (val.type === "date" || val.type === "string") ? extractDateKey(val.value) : null
      return Boolean(cellDateKey && target && cellDateKey > target)
    }
    case "before": {
      const target = val && (val.type === "date" || val.type === "string") ? extractDateKey(val.value) : null
      return Boolean(cellDateKey && target && cellDateKey < target)
    }
    case "between": {
      if (!cellDateKey || !val || val.type !== "dateRange") return false
      const s = extractDateKey(val.value.start)
      const e = extractDateKey(val.value.end)
      return Boolean(s && e && cellDateKey >= s && cellDateKey <= e)
    }
    case "contains": {
      const needle = extractOperandString(val).toLowerCase()
      return needle.length > 0 && cellText.includes(needle)
    }
    case "notContains": {
      const needle = extractOperandString(val).toLowerCase()
      return needle.length === 0 || !cellText.includes(needle)
    }
    case "startsWith": {
      const needle = extractOperandString(val).toLowerCase()
      return needle.length > 0 && cellText.startsWith(needle)
    }
    case "endsWith": {
      const needle = extractOperandString(val).toLowerCase()
      return needle.length > 0 && cellText.endsWith(needle)
    }
    case "includeAnyOf":
    case "includeAll":
    case "notIncludeAnyOf":
    case "notIncludeAll": {
      const needles = extractOperandStrings(val).map((s) => s.toLowerCase())
      const items = extractSetTokens(cell, col)
      const has = (n: string) => items.includes(n)
      if (method === "includeAnyOf") return needles.some(has)
      if (method === "includeAll") return needles.every(has)
      if (method === "notIncludeAnyOf") return !needles.some(has)
      return !needles.every(has)
    }
    case "is":
    case "isNot": {
      const eq = evalIsLocally(cell, col, val)
      return method === "is" ? eq : !eq
    }
    case "eq":
    case "neq":
    case "gt":
    case "lt":
    case "gte":
    case "lte": {
      const targetNum = extractOperandNumber(val)
      if (cellNum !== null && targetNum !== null) {
        const eps = 1e-9
        if (method === "eq") return Math.abs(cellNum - targetNum) < eps
        if (method === "neq") return Math.abs(cellNum - targetNum) >= eps
        if (method === "gt") return cellNum > targetNum + eps
        if (method === "lt") return cellNum < targetNum - eps
        if (method === "gte") return cellNum >= targetNum - eps
        return cellNum <= targetNum + eps
      }
      if (method === "eq") return !isCellEmpty(cell) && evalIsLocally(cell, col, val)
      if (method === "neq") return !isCellEmpty(cell) && !evalIsLocally(cell, col, val)
      return false
    }
  }
}

function extractOperandString(val: FilterValue | null): string {
  if (!val) return ""
  switch (val.type) {
    case "string":
    case "date":
      return val.value
    case "number":
      return String(val.value)
    case "bool":
      return String(val.value)
    case "strings":
      return val.value[0] ?? ""
    case "dateRange":
      return val.value.start
  }
}

function extractOperandStrings(val: FilterValue | null): string[] {
  if (!val) return []
  switch (val.type) {
    case "strings":
      return val.value
    case "string":
    case "date":
      return val.value ? [val.value] : []
    case "number":
      return [String(val.value)]
    case "bool":
      return [String(val.value)]
    case "dateRange":
      return [val.value.start, val.value.end]
  }
}

function extractOperandNumber(val: FilterValue | null): number | null {
  if (!val) return null
  if (val.type === "number") return val.value
  if (val.type === "string" && val.value.trim() !== "") {
    const n = Number(val.value)
    return Number.isNaN(n) ? null : n
  }
  return null
}

function extractSetTokens(cell: DbCellValue, col?: DbColumn): string[] {
  const out: string[] = []
  if (cell.type === "multiSelect") {
    for (const id of cell.value) {
      out.push(id.toLowerCase())
      const opt = col ? findOptionByIdOrLabel(col, id) : undefined
      if (opt) out.push(opt.label.toLowerCase())
    }
  } else if (cell.type === "select" && cell.value) {
    out.push(cell.value.toLowerCase())
    const opt = col ? findOptionByIdOrLabel(col, cell.value) : undefined
    if (opt) out.push(opt.label.toLowerCase())
  } else if (cell.type === "text" && cell.value) {
    out.push(cell.value.toLowerCase())
  }
  return out
}

function evalIsLocally(cell: DbCellValue, col: DbColumn | undefined, val: FilterValue | null): boolean {
  if (isCellEmpty(cell)) {
    if (!val) return true
    if (val.type === "string") return val.value.trim() === ""
    if (val.type === "strings") return val.value.length === 0
    return false
  }
  if (cell.type === "checkbox") {
    const b = val?.type === "bool" ? val.value : val?.type === "string" ? val.value === "true" : null
    return b !== null && cell.value === b
  }
  if (cell.type === "number" || cell.type === "progress") {
    const n = extractOperandNumber(val)
    return n !== null && Math.abs(cell.value - n) < 1e-9
  }
  if (cell.type === "date" || cell.type === "timestamp") {
    const a = cell.type === "date" ? extractDateKey(cell.value.start) : extractDateKey(cell.value)
    const b = extractDateKey(extractOperandString(val))
    return Boolean(a && b && a === b)
  }
  if (cell.type === "select" && cell.value) {
    const expected = extractOperandString(val).toLowerCase()
    const opt = col ? findOptionByIdOrLabel(col, cell.value) : undefined
    return cell.value.toLowerCase() === expected || (opt ? opt.label.toLowerCase() === expected : false)
  }
  const expected = extractOperandString(val).toLowerCase()
  return getCellText(cell).toLowerCase() === expected
}

function sortRowsLocally(rows: DbRow[], sorts: DbSort[], colMap: Map<string, DbColumn>): DbRow[] {
  const copy = [...rows]
  copy.sort((a, b) => {
    for (const sort of sorts) {
      const col = colMap.get(sort.columnId)
      const ca = col ? getEffectiveCell(a, col) : a.cells[sort.columnId] ?? { type: "empty" }
      const cb = col ? getEffectiveCell(b, col) : b.cells[sort.columnId] ?? { type: "empty" }
      const ea = isCellEmpty(ca)
      const eb = isCellEmpty(cb)
      if (ea && eb) continue
      if (ea) return 1
      if (eb) return -1

      let cmp = 0
      if ((ca.type === "number" || ca.type === "progress") && (cb.type === "number" || cb.type === "progress")) {
        cmp = ca.value - cb.value
      } else if (ca.type === "checkbox" && cb.type === "checkbox") {
        cmp = Number(ca.value) - Number(cb.value)
      } else if (ca.type === "select" && cb.type === "select" && col) {
        const opts = getColumnOptions(col)
        const ia = opts.findIndex((o) => o.id === ca.value || o.label.toLowerCase() === (ca.value ?? "").toLowerCase())
        const ib = opts.findIndex((o) => o.id === cb.value || o.label.toLowerCase() === (cb.value ?? "").toLowerCase())
        cmp = ia !== -1 && ib !== -1 ? ia - ib : (ca.value ?? "").localeCompare(cb.value ?? "")
      } else {
        cmp = getCellText(ca).toLowerCase().localeCompare(getCellText(cb).toLowerCase())
      }
      if (cmp !== 0) {
        return sort.direction === "asc" ? cmp : -cmp
      }
    }
    if (a.order !== b.order) return a.order - b.order
    if (a.createdAt !== b.createdAt) return a.createdAt.localeCompare(b.createdAt)
    return a.id.localeCompare(b.id)
  })
  return copy
}

export function resolveKanbanGroupColumn(db: DatabaseModel, view: DbView): DbColumn | undefined {
  if (view.groupBy) {
    const found = db.columns.find((c) => c.id === view.groupBy?.columnId)
    if (found) return found
  }
  return (
    db.columns.find((c) => c.columnType.type === "select") ??
    db.columns.find((c) => c.columnType.type === "checkbox") ??
    db.columns.find((c) => c.columnType.type === "multiSelect")
  )
}

export function resolveCalendarDateColumn(db: DatabaseModel, view: DbView): DbColumn | undefined {
  if (view.dateColumnId) {
    const found = db.columns.find((c) => c.id === view.dateColumnId)
    if (found) return found
  }
  return (
    db.columns.find((c) => c.columnType.type === "date") ??
    db.columns.find((c) => c.columnType.type === "createdTime" || c.columnType.type === "updatedTime")
  )
}

export function resolveGalleryCoverColumn(db: DatabaseModel, view: DbView): DbColumn | undefined {
  if (view.coverColumnId) {
    const found = db.columns.find((c) => c.id === view.coverColumnId)
    if (found) return found
  }
  return db.columns.find((c) => c.columnType.type === "image")
}

function groupRowsLocally(
  rows: DbRow[],
  column: DbColumn,
  direction: SortDirection,
  hideEmpty: boolean,
  kanbanMode: boolean,
): DatabaseRowGroup[] {
  if (column.columnType.type === "select" || column.columnType.type === "multiSelect") {
    const options = column.columnType.options
    const lanes: DatabaseRowGroup[] = options.map((opt) => ({
      key: opt.id,
      label: opt.label,
      rows: [],
    }))
    if (direction === "desc") lanes.reverse()
    const noStatus: DbRow[] = []
    const adhoc = new Map<string, DbRow[]>()

    for (const row of rows) {
      const cell = getEffectiveCell(row, column)
      const ids: string[] =
        cell.type === "select" && cell.value
          ? [cell.value]
          : cell.type === "multiSelect"
            ? cell.value
            : cell.type === "text" && cell.value.trim()
              ? [cell.value.trim()]
              : []

      if (ids.length === 0) {
        noStatus.push(row)
        continue
      }
      const seen = new Set<string>()
      for (const id of ids) {
        if (seen.has(id)) continue
        seen.add(id)
        const lane = lanes.find((l) => l.key === id || l.label.toLowerCase() === id.toLowerCase())
        if (lane) {
          lane.rows.push(row)
        } else {
          const list = adhoc.get(id) ?? []
          list.push(row)
          adhoc.set(id, list)
        }
      }
    }

    for (const [k, rs] of adhoc.entries()) {
      lanes.push({ key: k, label: k, rows: rs })
    }

    const filtered = hideEmpty ? lanes.filter((l) => l.rows.length > 0) : lanes
    if (!hideEmpty || noStatus.length > 0) {
      filtered.push({
        key: "__no_status__",
        label: kanbanMode ? "Unassigned" : "No Status",
        rows: noStatus,
      })
    }
    return filtered
  }

  if (column.columnType.type === "checkbox") {
    const unchecked: DbRow[] = []
    const checked: DbRow[] = []
    const empty: DbRow[] = []
    for (const row of rows) {
      const cell = getEffectiveCell(row, column)
      if (cell.type === "checkbox" && cell.value) checked.push(row)
      else if (cell.type === "checkbox") unchecked.push(row)
      else empty.push(row)
    }
    const lanes: DatabaseRowGroup[] =
      direction === "asc"
        ? [
            { key: "false", label: "Unchecked", rows: unchecked },
            { key: "true", label: "Checked", rows: checked },
          ]
        : [
            { key: "true", label: "Checked", rows: checked },
            { key: "false", label: "Unchecked", rows: unchecked },
          ]
    if (empty.length > 0 || (kanbanMode && !hideEmpty)) {
      lanes.push({ key: "__no_status__", label: "Unassigned", rows: empty })
    }
    return hideEmpty ? lanes.filter((l) => l.rows.length > 0) : lanes
  }

  const buckets = new Map<string, { label: string; rows: DbRow[] }>()
  const emptyRows: DbRow[] = []
  for (const row of rows) {
    const cell = getEffectiveCell(row, column)
    if (isCellEmpty(cell)) {
      emptyRows.push(row)
      continue
    }
    const label = getCellText(cell).trim()
    if (!label) {
      emptyRows.push(row)
      continue
    }
    const existing = buckets.get(label)
    if (existing) existing.rows.push(row)
    else buckets.set(label, { label, rows: [row] })
  }

  const groups: DatabaseRowGroup[] = Array.from(buckets.entries())
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, v]) => ({ key, label: v.label, rows: v.rows }))
  if (direction === "desc") groups.reverse()
  if (emptyRows.length > 0 || (kanbanMode && !hideEmpty)) {
    groups.push({
      key: kanbanMode ? "__no_status__" : "__empty__",
      label: kanbanMode ? "Unassigned" : "Empty",
      rows: emptyRows,
    })
  }
  return hideEmpty ? groups.filter((g) => g.rows.length > 0) : groups
}

export function evaluateDatabaseViewLocally(
  db: DatabaseModel,
  view: DbView,
  firstDayOfWeek = 0,
): { groups: DatabaseRowGroup[]; totalRows: number } {
  const colMap = new Map(db.columns.map((c) => [c.id, c]))
  const matched = db.rows.filter((row) =>
    view.filters.every((f) => matchesFilterLocally(row, f, colMap, firstDayOfWeek)),
  )
  const sorted = sortRowsLocally(matched, view.sorts, colMap)

  if (view.kind === "kanban") {
    const groupCol = resolveKanbanGroupColumn(db, view)
    if (groupCol) {
      return {
        groups: groupRowsLocally(
          sorted,
          groupCol,
          view.groupBy?.direction ?? "asc",
          view.groupBy?.hideEmpty ?? false,
          true,
        ),
        totalRows: sorted.length,
      }
    }
    return {
      groups: [{ key: "all", label: "All", rows: sorted }],
      totalRows: sorted.length,
    }
  }

  if (view.kind === "calendar") {
    return {
      groups: [{ key: "all", label: "All", rows: sorted }],
      totalRows: sorted.length,
    }
  }

  if (view.groupBy) {
    const groupCol = colMap.get(view.groupBy.columnId)
    if (groupCol) {
      return {
        groups: groupRowsLocally(
          sorted,
          groupCol,
          view.groupBy.direction,
          view.groupBy.hideEmpty,
          false,
        ),
        totalRows: sorted.length,
      }
    }
  }

  return {
    groups: [{ key: "all", label: "All", rows: sorted }],
    totalRows: sorted.length,
  }
}

// -----------------------------------------------------------------------------
// Column Summary Aggregation (Table Footer)
// -----------------------------------------------------------------------------

export function computeColumnSummary(
  rows: DbRow[],
  column: DbColumn,
  mode?: NumberSummaryMode,
): { label: string; value: string } | null {
  if (column.columnType.type === "title") {
    return { label: "Count", value: String(rows.length) }
  }
  if (column.columnType.type === "number") {
    const nums: number[] = []
    for (const r of rows) {
      const c = getEffectiveCell(r, column)
      if (c.type === "number" && Number.isFinite(c.value)) nums.push(c.value)
    }
    const activeMode = mode ?? "sum"
    if (activeMode === "count") return { label: "Filled", value: String(nums.length) }
    if (nums.length === 0) return { label: activeMode.toUpperCase(), value: "—" }
    if (activeMode === "sum") {
      const total = nums.reduce((a, b) => a + b, 0)
      return { label: "Sum", value: formatNumberValue(total, column.columnType.format) }
    }
    if (activeMode === "avg") {
      const avg = nums.reduce((a, b) => a + b, 0) / nums.length
      return { label: "Avg", value: formatNumberValue(avg, column.columnType.format) }
    }
    if (activeMode === "min") {
      return { label: "Min", value: formatNumberValue(Math.min(...nums), column.columnType.format) }
    }
    return { label: "Max", value: formatNumberValue(Math.max(...nums), column.columnType.format) }
  }
  if (column.columnType.type === "progress") {
    const nums: number[] = []
    for (const r of rows) {
      const c = getEffectiveCell(r, column)
      if (c.type === "progress" && Number.isFinite(c.value)) nums.push(c.value)
    }
    const activeMode = mode ?? "avg"
    if (activeMode === "count") return { label: "Filled", value: String(nums.length) }
    if (nums.length === 0) return { label: "Avg", value: "—" }
    if (activeMode === "sum") {
      return { label: "Sum", value: `${nums.reduce((a, b) => a + b, 0)}%` }
    }
    if (activeMode === "min") return { label: "Min", value: `${Math.min(...nums)}%` }
    if (activeMode === "max") return { label: "Max", value: `${Math.max(...nums)}%` }
    const avg = Math.round(nums.reduce((a, b) => a + b, 0) / nums.length)
    return { label: "Avg", value: `${avg}%` }
  }
  if (column.columnType.type === "checkbox") {
    let checked = 0
    for (const r of rows) {
      const c = getEffectiveCell(r, column)
      if (c.type === "checkbox" && c.value) checked += 1
    }
    return { label: "Checked", value: `${checked}/${rows.length}` }
  }
  let filled = 0
  for (const r of rows) {
    if (!isCellEmpty(getEffectiveCell(r, column))) filled += 1
  }
  return filled > 0 ? { label: "Filled", value: String(filled) } : null
}

// -----------------------------------------------------------------------------
// Group Cell Value Builder (for "+ Add in Group" & Kanban Drag/Move)
// -----------------------------------------------------------------------------

export function buildCellValueForGroupKey(
  column: DbColumn,
  groupKey: string,
  previousCell?: DbCellValue,
): DbCellValue {
  const isUnassigned = groupKey === "__no_status__" || groupKey === "__empty__"
  if (column.columnType.type === "select") {
    return { type: "select", value: isUnassigned ? null : groupKey }
  }
  if (column.columnType.type === "checkbox") {
    if (isUnassigned) return { type: "empty" }
    return { type: "checkbox", value: groupKey === "true" }
  }
  if (column.columnType.type === "multiSelect") {
    if (isUnassigned) return { type: "multiSelect", value: [] }
    const prev = previousCell?.type === "multiSelect" ? previousCell.value : []
    if (prev.includes(groupKey)) return { type: "multiSelect", value: prev }
    return { type: "multiSelect", value: [groupKey] }
  }
  if (isUnassigned) return { type: "empty" }
  return { type: "text", value: groupKey }
}

// -----------------------------------------------------------------------------
// CSV Export (Local Utility)
// -----------------------------------------------------------------------------

export function exportDatabaseToCsv(db: DatabaseModel, rows: DbRow[]): string {
  const esc = (s: string) => {
    if (/[",\n\r]/.test(s)) return `"${s.replace(/"/g, '""')}"`
    return s
  }
  const header = db.columns.map((c) => esc(c.name)).join(",")
  const lines = rows.map((row) =>
    db.columns
      .map((col) => {
        const cell = getEffectiveCell(row, col)
        if (cell.type === "number" && col.columnType.type === "number") {
          return esc(formatNumberValue(cell.value, col.columnType.format))
        }
        if (cell.type === "select" && cell.value) {
          return esc(findOptionByIdOrLabel(col, cell.value)?.label ?? cell.value)
        }
        if (cell.type === "multiSelect") {
          return esc(
            cell.value
              .map((id) => findOptionByIdOrLabel(col, id)?.label ?? id)
              .join("; "),
          )
        }
        return esc(getCellText(cell))
      })
      .join(","),
  )
  return [header, ...lines].join("\n")
}
