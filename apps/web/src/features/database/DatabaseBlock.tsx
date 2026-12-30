import * as React from "react"
import { toast } from "sonner"

import type {
  DatabaseModel,
  DbCellValue,
  DbColumn,
  DbColumnType,
  DbRow,
  DbView,
  DbViewKind,
  QueriedDatabaseView,
  SelectOption,
} from "@/api/types"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import {
  addDatabaseColumnRpc,
  addDatabaseRowRpc,
  createRowBackingDocRpc,
  deleteDatabaseColumnRpc,
  deleteDatabaseRowRpc,
  deleteDatabaseViewRpc,
  fetchDatabase,
  fetchWorkspaceCalendarStart,
  queryDatabaseViewRpc,
  reorderDatabaseRowRpc,
  saveDatabase,
  updateDatabaseCellRpc,
  updateDatabaseColumnRpc,
  upsertDatabaseViewRpc,
} from "./api"
import { CalendarView } from "./components/CalendarView"
import { DatabaseToolbar } from "./components/DatabaseToolbar"
import { GalleryView } from "./components/GalleryView"
import { KanbanView } from "./components/KanbanView"
import { ListView } from "./components/ListView"
import { RowDetailDrawer } from "./components/RowDetailDrawer"
import { TableView } from "./components/TableView"
import type { DatabaseActions, DatabaseBlockProps } from "./types"
import {
  COLUMN_TYPE_MAP,
  DEFAULT_STATUS_OPTIONS,
  VIEW_KIND_MAP,
  createLocalId,
  describeNumberFormat,
  evaluateDatabaseViewLocally,
  filterGroupsBySearch,
} from "./utils"

function resolveActiveView(db: DatabaseModel, preferredViewId?: string | null): DbView {
  if (preferredViewId) {
    const found = db.views.find((v) => v.id === preferredViewId)
    if (found) return found
  }
  const byActive = db.views.find((v) => v.id === db.activeViewId)
  if (byActive) return byActive
  if (db.views[0]) return db.views[0]
  return {
    id: "fallback-table",
    name: "Table",
    kind: "table",
    filters: [],
    sorts: [],
    groupBy: null,
    hiddenColumnIds: [],
    columnWidths: {},
    dateColumnId: null,
    coverColumnId: null,
  }
}

export function DatabaseBlock({
  workspaceId,
  docId: _docId,
  databaseId,
  database: controlledDatabase,
  onDatabaseChange,
  onOpenRowDoc,
  onConvertToBlocks,
  onConvertToGroup,
  compact = false,
}: DatabaseBlockProps): React.JSX.Element {
  const [db, setDb] = React.useState<DatabaseModel | null>(controlledDatabase ?? null)
  const [loading, setLoading] = React.useState<boolean>(!controlledDatabase)
  const [error, setError] = React.useState<string | null>(null)
  const [activeViewId, setActiveViewId] = React.useState<string>(
    controlledDatabase?.activeViewId ?? "",
  )
  const [queriedView, setQueriedView] = React.useState<QueriedDatabaseView | null>(null)
  const [searchText, setSearchText] = React.useState<string>("")
  const [detailRowId, setDetailRowId] = React.useState<string | null>(null)
  const [calendarFirstDayOfWeek, setCalendarFirstDayOfWeek] = React.useState<number>(0)
  const [queryTick, setQueryTick] = React.useState<number>(0)

  const querySeqRef = React.useRef(0)
  const dbRef = React.useRef<DatabaseModel | null>(db)
  dbRef.current = db

  // Keep synced with controlled prop when provided by parent
  React.useEffect(() => {
    if (controlledDatabase) {
      setDb(controlledDatabase)
      setLoading(false)
      setError(null)
      setActiveViewId((prev) => {
        if (prev && controlledDatabase.views.some((v) => v.id === prev)) return prev
        return controlledDatabase.activeViewId || controlledDatabase.views[0]?.id || ""
      })
    }
  }, [controlledDatabase])

  // Fetch workspace calendar week start preference
  React.useEffect(() => {
    let cancelled = false
    fetchWorkspaceCalendarStart(workspaceId).then((dow) => {
      if (!cancelled) setCalendarFirstDayOfWeek(dow)
    })
    return () => {
      cancelled = true
    }
  }, [workspaceId])

  const loadFromEngine = React.useCallback(async () => {
    setLoading(true)
    setError(null)
    try {
      const fetched = await fetchDatabase(workspaceId, databaseId)
      setDb(fetched)
      setActiveViewId((prev) => {
        if (prev && fetched.views.some((v) => v.id === prev)) return prev
        return fetched.activeViewId || fetched.views[0]?.id || ""
      })
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load database")
    } finally {
      setLoading(false)
    }
  }, [workspaceId, databaseId])

  // Load on mount if not pre-supplied
  React.useEffect(() => {
    if (!controlledDatabase) {
      void loadFromEngine()
    }
  }, [controlledDatabase, loadFromEngine])

  const activeView = React.useMemo(
    () => (db ? resolveActiveView(db, activeViewId) : null),
    [db, activeViewId],
  )

  // Query authoritative Rust la-query engine whenever db revision or activeView changes
  React.useEffect(() => {
    if (!db || !activeView) return
    const viewExists = db.views.some((v) => v.id === activeView.id)
    if (!viewExists) return

    const seq = ++querySeqRef.current
    queryDatabaseViewRpc(workspaceId, db.id, activeView.id)
      .then((res) => {
        if (querySeqRef.current === seq) {
          setQueriedView(res)
        }
      })
      .catch(() => {
        // Fallback to local evaluation seamlessly if query RPC fails transiently
        if (querySeqRef.current === seq) {
          setQueriedView(null)
        }
      })
  }, [workspaceId, db?.id, db?.updatedAt, activeView?.id, queryTick])

  const commitDb = React.useCallback(
    (updated: DatabaseModel, bumpQuery = false) => {
      dbRef.current = updated
      setDb(updated)
      setQueriedView(null)
      if (bumpQuery) setQueryTick((n) => n + 1)
      onDatabaseChange?.(updated)
    },
    [onDatabaseChange],
  )

  const runMutation = React.useCallback(
    async <T,>(task: () => Promise<T>, errorLabel: string): Promise<T | null> => {
      try {
        return await task()
      } catch (err) {
        const msg = err instanceof Error ? err.message : errorLabel
        toast.error(msg)
        return null
      }
    },
    [],
  )

  // Evaluate groups: prefer authoritative Rust QueriedDatabaseView when matching current view & db rows,
  // falling back immediately to matching local evaluation so mutations feel instantaneous
  const evaluated = React.useMemo(() => {
    if (!db || !activeView) {
      return { groups: [], totalRows: 0 }
    }
    const base =
      queriedView &&
      queriedView.databaseId === db.id &&
      queriedView.viewId === activeView.id
        ? { groups: queriedView.groups, totalRows: queriedView.totalRows }
        : evaluateDatabaseViewLocally(db, activeView, calendarFirstDayOfWeek)

    return filterGroupsBySearch(base.groups, db.columns, searchText)
  }, [db, activeView, queriedView, calendarFirstDayOfWeek, searchText])

  const visibleColumns = React.useMemo(() => {
    if (!db || !activeView) return []
    const hidden = new Set(activeView.hiddenColumnIds)
    const filtered = db.columns.filter((c) => !hidden.has(c.id))
    return filtered.length > 0 ? filtered : db.columns.slice(0, 1)
  }, [db, activeView])

  // Actions surface shared across toolbar, all 5 views, and Row Detail Drawer
  const actions: DatabaseActions | null = React.useMemo(() => {
    if (!db || !activeView) return null

    const latest = () => dbRef.current ?? db

    const selectView = async (viewId: string) => {
      setActiveViewId(viewId)
      const cur = latest()
      if (cur.activeViewId !== viewId) {
        const optimistic = { ...cur, activeViewId: viewId }
        commitDb(optimistic)
        const saved = await runMutation(
          () => saveDatabase(workspaceId, optimistic),
          "Failed to switch view",
        )
        if (saved) commitDb(saved, true)
      }
    }

    const addView = async (kind: DbViewKind, customName?: string) => {
      const cur = latest()
      const meta = VIEW_KIND_MAP[kind]
      const existingSameKind = cur.views.filter((v) => v.kind === kind).length
      const defaultName =
        customName?.trim() ||
        (existingSameKind === 0 ? meta.defaultName : `${meta.defaultName} ${existingSameKind + 1}`)

      const selectCol = cur.columns.find((c) => c.columnType.type === "select")
      const dateCol = cur.columns.find((c) => c.columnType.type === "date")
      const imageCol = cur.columns.find((c) => c.columnType.type === "image")

      const newView: DbView = {
        id: createLocalId("view"),
        name: defaultName,
        kind,
        filters: [],
        sorts: [],
        groupBy:
          kind === "kanban" && selectCol
            ? { columnId: selectCol.id, direction: "asc", hideEmpty: false }
            : null,
        hiddenColumnIds: [],
        columnWidths: {},
        dateColumnId: kind === "calendar" ? dateCol?.id ?? null : null,
        coverColumnId: kind === "gallery" ? imageCol?.id ?? null : null,
      }

      const created = await runMutation(
        () => upsertDatabaseViewRpc(workspaceId, cur.id, newView),
        "Failed to create view",
      )
      if (created) {
        setActiveViewId(newView.id)
        const withActive = { ...created, activeViewId: newView.id }
        commitDb(withActive)
        const saved = await runMutation(
          () => saveDatabase(workspaceId, withActive),
          "Failed to activate view",
        )
        if (saved) commitDb(saved, true)
      }
    }

    const updateView = async (view: DbView) => {
      const cur = latest()
      const optimistic: DatabaseModel = {
        ...cur,
        views: cur.views.map((v) => (v.id === view.id ? view : v)),
      }
      commitDb(optimistic)
      const saved = await runMutation(
        () => upsertDatabaseViewRpc(workspaceId, cur.id, view),
        "Failed to update view",
      )
      if (saved) commitDb(saved, true)
    }

    const deleteView = async (viewId: string) => {
      const cur = latest()
      if (cur.views.length <= 1) return
      const saved = await runMutation(
        () => deleteDatabaseViewRpc(workspaceId, cur.id, viewId),
        "Failed to delete view",
      )
      if (saved) {
        setActiveViewId(saved.activeViewId || saved.views[0]?.id || "")
        commitDb(saved, true)
      }
    }

    const updateTitle = async (title: string) => {
      const cur = latest()
      const optimistic = { ...cur, title }
      commitDb(optimistic)
      const saved = await runMutation(
        () => saveDatabase(workspaceId, optimistic),
        "Failed to rename database",
      )
      if (saved) commitDb(saved, true)
    }

    const addColumn = async (name: string, columnType: DbColumnType) => {
      const cur = latest()
      const col: DbColumn = {
        id: createLocalId("col"),
        name: name.trim() || COLUMN_TYPE_MAP[columnType.type].defaultName,
        columnType,
        width: COLUMN_TYPE_MAP[columnType.type].defaultWidth,
      }
      const saved = await runMutation(
        () => addDatabaseColumnRpc(workspaceId, cur.id, col),
        "Failed to add property",
      )
      if (saved) commitDb(saved, true)
    }

    const updateColumn = async (column: DbColumn) => {
      const cur = latest()
      const optimistic: DatabaseModel = {
        ...cur,
        columns: cur.columns.map((c) => (c.id === column.id ? column : c)),
      }
      commitDb(optimistic)
      const saved = await runMutation(
        () => updateDatabaseColumnRpc(workspaceId, cur.id, column),
        "Failed to update property",
      )
      if (saved) commitDb(saved, true)
    }

    const deleteColumn = async (columnId: string) => {
      const cur = latest()
      const saved = await runMutation(
        () => deleteDatabaseColumnRpc(workspaceId, cur.id, columnId),
        "Failed to delete property",
      )
      if (saved) commitDb(saved, true)
    }

    const reorderColumns = async (nextColumns: DbColumn[]) => {
      const cur = latest()
      const optimistic: DatabaseModel = { ...cur, columns: nextColumns }
      commitDb(optimistic)
      const saved = await runMutation(
        () => saveDatabase(workspaceId, optimistic),
        "Failed to reorder properties",
      )
      if (saved) commitDb(saved, true)
    }

    const addSelectOption = async (
      columnId: string,
      option: SelectOption,
    ): Promise<DbColumn | null> => {
      const cur = latest()
      const target = cur.columns.find((c) => c.id === columnId)
      if (
        !target ||
        (target.columnType.type !== "select" && target.columnType.type !== "multiSelect")
      ) {
        return null
      }
      const updatedCol: DbColumn = {
        ...target,
        columnType: {
          ...target.columnType,
          options: [...target.columnType.options, option],
        },
      }
      await updateColumn(updatedCol)
      return updatedCol
    }

    const addRow = async (
      cells?: Record<string, DbCellValue>,
      createDoc = false,
    ): Promise<DbRow | null> => {
      const cur = latest()
      const prevIds = new Set(cur.rows.map((r) => r.id))
      const saved = await runMutation(
        () => addDatabaseRowRpc(workspaceId, cur.id, cells, createDoc),
        "Failed to add record",
      )
      if (!saved) return null
      commitDb(saved, true)
      return saved.rows.find((r) => !prevIds.has(r.id)) ?? saved.rows[saved.rows.length - 1] ?? null
    }

    const updateCell = async (rowId: string, columnId: string, value: DbCellValue) => {
      const cur = latest()
      const optimistic: DatabaseModel = {
        ...cur,
        rows: cur.rows.map((r) =>
          r.id === rowId
            ? {
                ...r,
                cells: { ...r.cells, [columnId]: value },
                updatedAt: new Date().toISOString(),
              }
            : r,
        ),
      }
      commitDb(optimistic)
      const saved = await runMutation(
        () => updateDatabaseCellRpc(workspaceId, cur.id, rowId, columnId, value),
        "Failed to update cell",
      )
      if (saved) commitDb(saved, true)
    }

    const deleteRow = async (rowId: string) => {
      const cur = latest()
      const saved = await runMutation(
        () => deleteDatabaseRowRpc(workspaceId, cur.id, rowId),
        "Failed to delete record",
      )
      if (saved) commitDb(saved, true)
    }

    const reorderRow = async (rowId: string, newOrder: number) => {
      const cur = latest()
      const saved = await runMutation(
        () => reorderDatabaseRowRpc(workspaceId, cur.id, rowId, newOrder),
        "Failed to reorder record",
      )
      if (saved) commitDb(saved, true)
    }

    const openRowDoc = async (row: DbRow) => {
      if (!onOpenRowDoc) return
      if (row.docId) {
        onOpenRowDoc(row.docId)
        return
      }
      const cur = latest()
      const titleCol = cur.columns.find((c) => c.columnType.type === "title")
      const cell = titleCol ? row.cells[titleCol.id] : undefined
      const title = cell?.type === "text" && cell.value.trim() ? cell.value.trim() : "Untitled"
      const createdDoc = await runMutation(
        () => createRowBackingDocRpc(workspaceId, title),
        "Failed to create linked page",
      )
      if (!createdDoc) return
      const fresh = latest()
      const linkedDb: DatabaseModel = {
        ...fresh,
        rows: fresh.rows.map((r) => (r.id === row.id ? { ...r, docId: createdDoc.id } : r)),
      }
      const saved = await runMutation(
        () => saveDatabase(workspaceId, linkedDb),
        "Failed to link page to record",
      )
      if (saved) commitDb(saved, true)
      onOpenRowDoc(createdDoc.id)
    }

    const ensureDateColumn = async (): Promise<DbColumn | null> => {
      const cur = latest()
      const existing = cur.columns.find((c) => c.columnType.type === "date")
      if (existing) return existing
      const col: DbColumn = {
        id: createLocalId("col"),
        name: "Due Date",
        columnType: { type: "date" },
        width: 150,
      }
      const saved = await runMutation(
        () => addDatabaseColumnRpc(workspaceId, cur.id, col),
        "Failed to add Date property",
      )
      if (!saved) return null
      commitDb(saved, true)
      return saved.columns.find((c) => c.id === col.id) ?? col
    }

    const ensureStatusColumn = async (): Promise<DbColumn | null> => {
      const cur = latest()
      const existing = cur.columns.find((c) => c.columnType.type === "select")
      if (existing) return existing
      const col: DbColumn = {
        id: createLocalId("col"),
        name: "Status",
        columnType: {
          type: "select",
          options: DEFAULT_STATUS_OPTIONS.map((o) => ({ ...o })),
        },
        width: 150,
      }
      const saved = await runMutation(
        () => addDatabaseColumnRpc(workspaceId, cur.id, col),
        "Failed to add Status property",
      )
      if (!saved) return null
      commitDb(saved, true)
      return saved.columns.find((c) => c.id === col.id) ?? col
    }

    return {
      workspaceId,
      database: db,
      activeView,
      visibleColumns,
      groups: evaluated.groups,
      totalRows: evaluated.totalRows,
      searchText,
      setSearchText,
      selectView,
      addView,
      updateView,
      deleteView,
      updateTitle,
      addColumn,
      updateColumn,
      deleteColumn,
      reorderColumns,
      addSelectOption,
      addRow,
      updateCell,
      deleteRow,
      reorderRow,
      openRowDetail: (rowId: string) => setDetailRowId(rowId),
      openRowDoc,
      ensureDateColumn,
      ensureStatusColumn,
      formatNumberFormat: describeNumberFormat,
    }
  }, [
    db,
    activeView,
    visibleColumns,
    evaluated.groups,
    evaluated.totalRows,
    searchText,
    workspaceId,
    commitDb,
    runMutation,
    onOpenRowDoc,
  ])

  const activeDetailRow = React.useMemo(
    () => (db && detailRowId ? db.rows.find((r) => r.id === detailRowId) ?? null : null),
    [db, detailRowId],
  )

  if (loading && !db) {
    return (
      <Paper
        stock="paper"
        rules="none"
        tilt={false}
        data-testid="db-block"
        className="flex items-center justify-center gap-2 border border-(--ll-line-soft) p-8 text-sm text-ink-muted"
      >
        <Icon name="loader-circle" size={16} className="animate-spin text-ink-you" />
        <span>Loading database…</span>
      </Paper>
    )
  }

  if (error && !db) {
    return (
      <Paper
        stock="paper"
        rules="none"
        tilt={false}
        data-testid="db-block"
        className="flex flex-col items-center gap-3 border border-destructive/40 p-6 text-center"
      >
        <Icon name="circle-alert" size={22} className="text-destructive" />
        <p className="text-sm text-ink">{error}</p>
        <Button type="button" size="sm" variant="outline" onClick={() => void loadFromEngine()}>
          <Icon name="rotate-cw" size={14} />
          <span>Retry</span>
        </Button>
      </Paper>
    )
  }

  if (!db || !activeView || !actions) {
    return <div data-testid="db-block" />
  }

  return (
    <Paper
      stock="paper"
      rules="none"
      tilt={false}
      data-testid="db-block"
      data-database-id={db.id}
      className={cn(
        "flex w-full flex-col gap-3 border border-(--ll-line) text-ink",
        compact ? "p-3" : "p-4 sm:p-5",
      )}
    >
      <DatabaseToolbar
        actions={actions}
        compact={compact}
        onConvertToBlocks={
          onConvertToBlocks ? () => onConvertToBlocks(db.id) : undefined
        }
        onConvertToGroup={
          onConvertToGroup ? () => onConvertToGroup(db.id) : undefined
        }
      />

      <div className="min-w-0">
        {activeView.kind === "table" ? (
          <TableView actions={actions} compact={compact} />
        ) : activeView.kind === "kanban" ? (
          <KanbanView actions={actions} compact={compact} />
        ) : activeView.kind === "calendar" ? (
          <CalendarView
            actions={actions}
            initialFirstDayOfWeek={calendarFirstDayOfWeek}
          />
        ) : activeView.kind === "gallery" ? (
          <GalleryView actions={actions} compact={compact} />
        ) : (
          <ListView actions={actions} />
        )}
      </div>

      <RowDetailDrawer
        row={activeDetailRow}
        open={activeDetailRow !== null}
        onOpenChange={(open) => {
          if (!open) setDetailRowId(null)
        }}
        actions={actions}
        canOpenDoc={Boolean(onOpenRowDoc)}
      />
    </Paper>
  )
}
