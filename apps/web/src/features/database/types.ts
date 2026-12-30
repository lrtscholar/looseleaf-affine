import type {
  DatabaseId,
  DatabaseModel,
  DatabaseRowGroup,
  DbCellValue,
  DbColumn,
  DbColumnType,
  DbRow,
  DbView,
  DbViewKind,
  DocId,
  FilterMethod,
  NumberFormat,
  SelectOption,
  WorkspaceId,
} from "@/api/types"
import type { IconName } from "@/lib/ink/art/icons"

export interface DatabaseBlockProps {
  workspaceId: WorkspaceId
  docId: DocId
  databaseId: DatabaseId
  database?: DatabaseModel
  onDatabaseChange?: (db: DatabaseModel) => void
  onOpenRowDoc?: (docId: DocId) => void
  onConvertToBlocks?: (databaseId: DatabaseId) => Promise<void>
  onConvertToGroup?: (databaseId: DatabaseId) => Promise<void>
  compact?: boolean
}

export type DbColumnKind = DbColumnType["type"]

export interface ColumnTypeMeta {
  type: DbColumnKind
  label: string
  description: string
  icon: IconName
  defaultName: string
  defaultWidth: number
  createDefaultType: () => DbColumnType
}

export interface ViewKindMeta {
  kind: DbViewKind
  label: string
  defaultName: string
  icon: IconName
}

export type NumberSummaryMode = "sum" | "avg" | "min" | "max" | "count"

export interface CurrencyOption {
  code: string
  symbol: string
  label: string
}

export type FilterValueKind =
  | "none"
  | "text"
  | "number"
  | "bool"
  | "select"
  | "multiSelect"
  | "date"
  | "dateRange"

export interface FilterOperatorMeta {
  method: FilterMethod
  label: string
  shortLabel: string
  valueKind: FilterValueKind
}

export interface DatabaseActions {
  workspaceId: WorkspaceId
  database: DatabaseModel
  activeView: DbView
  visibleColumns: DbColumn[]
  groups: DatabaseRowGroup[]
  totalRows: number
  searchText: string
  setSearchText: (q: string) => void
  selectView: (viewId: string) => Promise<void>
  addView: (kind: DbViewKind, name?: string) => Promise<void>
  updateView: (view: DbView) => Promise<void>
  deleteView: (viewId: string) => Promise<void>
  updateTitle: (title: string) => Promise<void>
  addColumn: (name: string, columnType: DbColumnType) => Promise<void>
  updateColumn: (column: DbColumn) => Promise<void>
  deleteColumn: (columnId: string) => Promise<void>
  reorderColumns: (nextColumns: DbColumn[]) => Promise<void>
  addSelectOption: (columnId: string, option: SelectOption) => Promise<DbColumn | null>
  addRow: (cells?: Record<string, DbCellValue>, createDoc?: boolean) => Promise<DbRow | null>
  updateCell: (rowId: string, columnId: string, value: DbCellValue) => Promise<void>
  deleteRow: (rowId: string) => Promise<void>
  reorderRow: (rowId: string, newOrder: number) => Promise<void>
  openRowDetail: (rowId: string) => void
  openRowDoc: (row: DbRow) => Promise<void>
  ensureDateColumn: () => Promise<DbColumn | null>
  ensureStatusColumn: () => Promise<DbColumn | null>
  formatNumberFormat: (format: NumberFormat) => string
}
