import * as React from "react"

import type { DbCellValue, DbColumn, DbRow } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import {
  Table,
  TableBody,
  TableCell,
  TableFooter,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { cn } from "@/lib/utils"
import type { DatabaseActions, NumberSummaryMode } from "../types"
import {
  COLUMN_TYPE_MAP,
  buildCellValueForGroupKey,
  computeColumnSummary,
  findOptionByIdOrLabel,
  optionChipStyle,
  resolveOptionColor,
} from "../utils"
import { CellEditor } from "./CellEditor"
import { AddColumnPopover, ColumnHeaderMenu } from "./ColumnConfigPopover"

export interface TableViewProps {
  actions: DatabaseActions
  compact?: boolean
}

const SUMMARY_CYCLE: readonly NumberSummaryMode[] = ["sum", "avg", "min", "max", "count"]

export function TableView({ actions, compact = false }: TableViewProps) {
  const { database, activeView, visibleColumns, groups, workspaceId } = actions
  const [collapsedGroups, setCollapsedGroups] = React.useState<Record<string, boolean>>({})
  const [summaryModes, setSummaryModes] = React.useState<Record<string, NumberSummaryMode>>({})

  const groupColumn = activeView.groupBy
    ? database.columns.find((c) => c.id === activeView.groupBy?.columnId)
    : undefined
  const isGrouped = Boolean(groupColumn)

  const allVisibleRows = React.useMemo(() => {
    const map = new Map<string, DbRow>()
    for (const g of groups) {
      for (const r of g.rows) map.set(r.id, r)
    }
    return Array.from(map.values())
  }, [groups])

  const sortMap = React.useMemo(() => {
    const m = new Map<string, "asc" | "desc">()
    for (const s of activeView.sorts) {
      if (!m.has(s.columnId)) m.set(s.columnId, s.direction)
    }
    return m
  }, [activeView.sorts])

  const toggleGroupCollapsed = (key: string) => {
    setCollapsedGroups((prev) => ({ ...prev, [key]: !prev[key] }))
  }

  const cycleSummaryMode = (colId: string, defaultMode: NumberSummaryMode) => {
    setSummaryModes((prev) => {
      const current = prev[colId] ?? defaultMode
      const idx = SUMMARY_CYCLE.indexOf(current)
      return { ...prev, [colId]: SUMMARY_CYCLE[(idx + 1) % SUMMARY_CYCLE.length] }
    })
  }

  const handleSortFromHeader = async (columnId: string, direction: "asc" | "desc") => {
    const rest = activeView.sorts.filter((s) => s.columnId !== columnId)
    await actions.updateView({
      ...activeView,
      sorts: [{ columnId, direction }, ...rest],
    })
  }

  const handleGroupFromHeader = async (columnId: string) => {
    await actions.updateView({
      ...activeView,
      groupBy: { columnId, direction: "asc", hideEmpty: false },
    })
  }

  const handleHideColumn = async (columnId: string) => {
    if (activeView.hiddenColumnIds.includes(columnId)) return
    await actions.updateView({
      ...activeView,
      hiddenColumnIds: [...activeView.hiddenColumnIds, columnId],
    })
  }

  const handleMoveColumn = async (columnId: string, delta: -1 | 1) => {
    const idx = database.columns.findIndex((c) => c.id === columnId)
    const target = idx + delta
    if (idx === -1 || target < 0 || target >= database.columns.length) return
    const next = [...database.columns]
    const [col] = next.splice(idx, 1)
    next.splice(target, 0, col)
    await actions.reorderColumns(next)
  }

  const handleAddRowInGroup = async (groupKey: string) => {
    if (!groupColumn) {
      await actions.addRow()
      return
    }
    const cells: Record<string, DbCellValue> = {
      [groupColumn.id]: buildCellValueForGroupKey(groupColumn, groupKey),
    }
    await actions.addRow(cells)
  }

  const handleReorderRow = async (row: DbRow, groupRows: DbRow[], idx: number, delta: -1 | 1) => {
    const targetRow = groupRows[idx + delta]
    if (!targetRow) return
    if (row.order === targetRow.order) {
      await actions.reorderRow(row.id, delta < 0 ? targetRow.order - 1 : targetRow.order + 1)
    } else {
      await actions.reorderRow(row.id, targetRow.order)
      await actions.reorderRow(targetRow.id, row.order)
    }
  }

  const titleColumnsCount = database.columns.filter((c) => c.columnType.type === "title").length

  const renderRow = (row: DbRow, groupRows: DbRow[], rowIndex: number) => (
    <TableRow
      key={row.id}
      data-testid={`db-table-row-${row.id}`}
      className="group/row"
    >
      {visibleColumns.map((col) => {
        const width = activeView.columnWidths[col.id] ?? col.width ?? COLUMN_TYPE_MAP[col.columnType.type].defaultWidth
        return (
          <TableCell
            key={col.id}
            style={{ minWidth: Math.max(88, Math.round(width * (compact ? 0.85 : 1))) }}
            className="border-e border-(--ll-line-soft)/45 py-1.5 align-middle last:border-e-0"
          >
            <CellEditor
              workspaceId={workspaceId}
              row={row}
              column={col}
              variant="table"
              onChange={(val) => actions.updateCell(row.id, col.id, val)}
              onAddSelectOption={actions.addSelectOption}
              onOpenRowDetail={() => actions.openRowDetail(row.id)}
              onOpenRowDoc={() => void actions.openRowDoc(row)}
            />
          </TableCell>
        )
      })}
      <TableCell className="w-20 px-1.5 text-end">
        <div className="flex items-center justify-end gap-0.5 opacity-60 transition-opacity group-hover/row:opacity-100">
          <button
            type="button"
            disabled={rowIndex === 0}
            aria-label="Move row up"
            onClick={() => void handleReorderRow(row, groupRows, rowIndex, -1)}
            className="rounded-sm p-1 text-ink-muted hover:bg-paper-shade hover:text-ink disabled:opacity-25"
          >
            <Icon name="chevron-up" size={12} />
          </button>
          <button
            type="button"
            disabled={rowIndex === groupRows.length - 1}
            aria-label="Move row down"
            onClick={() => void handleReorderRow(row, groupRows, rowIndex, 1)}
            className="rounded-sm p-1 text-ink-muted hover:bg-paper-shade hover:text-ink disabled:opacity-25"
          >
            <Icon name="chevron-down" size={12} />
          </button>
          <button
            type="button"
            aria-label="Delete row"
            data-testid={`db-delete-row-${row.id}`}
            onClick={() => void actions.deleteRow(row.id)}
            className="rounded-sm p-1 text-ink-muted hover:bg-destructive/15 hover:text-destructive"
          >
            <Icon name="trash" size={12} />
          </button>
        </div>
      </TableCell>
    </TableRow>
  )

  return (
    <div data-density="calm" data-testid="db-table-view" className="flex flex-col gap-2">
      <Table containerClassName="-m-1 w-[calc(100%+0.5rem)] p-1">
        <TableHeader>
          <TableRow>
            {visibleColumns.map((col: DbColumn) => {
              const meta = COLUMN_TYPE_MAP[col.columnType.type]
              const sortDir = sortMap.get(col.id)
              const schemaIndex = database.columns.findIndex((c) => c.id === col.id)
              const canDelete =
                col.columnType.type !== "title" || titleColumnsCount > 1
              const width =
                activeView.columnWidths[col.id] ?? col.width ?? meta.defaultWidth

              return (
                <TableHead
                  key={col.id}
                  aria-sort={
                    sortDir === "asc"
                      ? "ascending"
                      : sortDir === "desc"
                        ? "descending"
                        : "none"
                  }
                  style={{ minWidth: Math.max(88, Math.round(width * (compact ? 0.85 : 1))) }}
                  className="border-e border-(--ll-line-soft)/50 px-2 py-1.5"
                >
                  <ColumnHeaderMenu
                    column={col}
                    canDelete={canDelete}
                    canMoveLeft={schemaIndex > 0}
                    canMoveRight={schemaIndex < database.columns.length - 1}
                    onRename={(name) => actions.updateColumn({ ...col, name })}
                    onChangeColumn={(updated) => actions.updateColumn(updated)}
                    onSort={(dir) => handleSortFromHeader(col.id, dir)}
                    onGroupBy={() => handleGroupFromHeader(col.id)}
                    onHide={() => handleHideColumn(col.id)}
                    onMoveLeft={() => handleMoveColumn(col.id, -1)}
                    onMoveRight={() => handleMoveColumn(col.id, 1)}
                    onDelete={() => actions.deleteColumn(col.id)}
                  >
                    <button
                      type="button"
                      data-testid={`db-col-header-${col.id}`}
                      className="flex w-full items-center gap-1.5 rounded-sm px-1 py-0.5 text-start transition-colors hover:bg-hi-select/60"
                    >
                      <Icon name={meta.icon} size={13} className="shrink-0 text-ink-you" />
                      <span className="truncate">{col.name}</span>
                      {sortDir ? (
                        <Icon
                          name={sortDir === "asc" ? "arrow-up" : "arrow-down"}
                          size={12}
                          className="ms-auto shrink-0 text-ink"
                        />
                      ) : null}
                    </button>
                  </ColumnHeaderMenu>
                </TableHead>
              )
            })}

            {/* Add Column Header Button */}
            <TableHead className="w-20 px-1.5 text-end">
              <AddColumnPopover
                onAddColumn={actions.addColumn}
                align="end"
                trigger={
                  <button
                    type="button"
                    data-testid="db-add-column"
                    title="Add property"
                    aria-label="Add property"
                    className="inline-flex h-7 items-center gap-1 rounded-sm border border-dashed border-(--ll-line) px-2 font-hand text-xs font-semibold text-ink-soft hover:border-ink hover:bg-hi-select hover:text-ink"
                  >
                    <Icon name="plus" size={12} />
                    <span>Col</span>
                  </button>
                }
              />
            </TableHead>
          </TableRow>
        </TableHeader>

        <TableBody>
          {allVisibleRows.length === 0 && !isGrouped ? (
            <TableRow>
              <TableCell
                colSpan={visibleColumns.length + 1}
                className="py-8 text-center text-sm text-ink-muted"
              >
                <div className="flex flex-col items-center gap-2">
                  <span>No records match the current view.</span>
                  <Button
                    type="button"
                    size="xs"
                    variant="outline"
                    onClick={() => void actions.addRow()}
                  >
                    <Icon name="plus" size={12} />
                    <span>Add first record</span>
                  </Button>
                </div>
              </TableCell>
            </TableRow>
          ) : isGrouped ? (
            groups.map((group) => {
              const collapsed = Boolean(collapsedGroups[group.key])
              const opt = groupColumn
                ? findOptionByIdOrLabel(groupColumn, group.key)
                : undefined
              return (
                <React.Fragment key={group.key}>
                  <TableRow
                    className="bg-paper-shade/45"
                    data-testid={`db-table-group-${group.key}`}
                  >
                    <TableCell colSpan={visibleColumns.length + 1} className="py-1.5">
                      <div className="flex items-center justify-between gap-2">
                        <button
                          type="button"
                          onClick={() => toggleGroupCollapsed(group.key)}
                          className="inline-flex items-center gap-2 font-hand text-xs font-bold text-ink"
                        >
                          <Icon
                            name={collapsed ? "chevron-right" : "chevron-down"}
                            size={13}
                          />
                          {opt ? (
                            <span
                              className="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-semibold"
                              style={optionChipStyle(opt.color)}
                            >
                              <span
                                className="size-2 rounded-full"
                                style={{ backgroundColor: resolveOptionColor(opt.color) }}
                              />
                              <span>{group.label}</span>
                            </span>
                          ) : (
                            <span className="rounded-sm bg-slip px-2 py-0.5 text-xs font-semibold text-ink-soft">
                              {group.label}
                            </span>
                          )}
                          <Badge variant="outline" size="sm" className="ll-num font-mono">
                            {group.rows.length}
                          </Badge>
                        </button>

                        <button
                          type="button"
                          onClick={() => void handleAddRowInGroup(group.key)}
                          className="inline-flex items-center gap-1 rounded-sm px-2 py-0.5 text-xs font-semibold text-ink-soft hover:bg-hi-select hover:text-ink"
                        >
                          <Icon name="plus" size={11} />
                          <span>Add</span>
                        </button>
                      </div>
                    </TableCell>
                  </TableRow>
                  {!collapsed
                    ? group.rows.map((row, idx) => renderRow(row, group.rows, idx))
                    : null}
                </React.Fragment>
              )
            })
          ) : (
            (groups[0]?.rows ?? []).map((row, idx, list) => renderRow(row, list, idx))
          )}
        </TableBody>

        {/* Bottom Summary Bar (Count / Sum / Avg / Checked) */}
        <TableFooter data-testid="db-table-summary">
          <TableRow>
            {visibleColumns.map((col) => {
              const isNumeric =
                col.columnType.type === "number" || col.columnType.type === "progress"
              const defaultMode: NumberSummaryMode =
                col.columnType.type === "progress" ? "avg" : "sum"
              const summary = computeColumnSummary(
                allVisibleRows,
                col,
                summaryModes[col.id] ?? defaultMode,
              )

              if (!summary) {
                return <TableCell key={col.id} className="py-1.5 text-xs text-ink-muted" />
              }

              if (isNumeric) {
                return (
                  <TableCell key={col.id} className="py-1.5 text-end">
                    <button
                      type="button"
                      title="Click to switch summary (Sum / Avg / Min / Max / Filled)"
                      data-testid={`db-summary-${col.id}`}
                      onClick={() => cycleSummaryMode(col.id, defaultMode)}
                      className="ll-num inline-flex items-center gap-1.5 rounded-sm px-1.5 py-0.5 font-mono text-xs text-ink-soft hover:bg-hi-select hover:text-ink"
                    >
                      <span className="text-[10px] tracking-wide text-ink-muted uppercase">
                        {summary.label}
                      </span>
                      <span className="font-bold text-ink">{summary.value}</span>
                    </button>
                  </TableCell>
                )
              }

              return (
                <TableCell key={col.id} className="py-1.5">
                  <span
                    className="ll-num inline-flex items-center gap-1.5 font-mono text-xs text-ink-soft"
                    data-testid={`db-summary-${col.id}`}
                  >
                    <span className="text-[10px] tracking-wide text-ink-muted uppercase">
                      {summary.label}
                    </span>
                    <span className="font-bold text-ink">{summary.value}</span>
                  </span>
                </TableCell>
              )
            })}
            <TableCell className="py-1.5" />
          </TableRow>
        </TableFooter>
      </Table>

      {/* Bottom + New Row Button */}
      <div className="flex items-center justify-between pt-1">
        <button
          type="button"
          data-testid="db-table-add-row"
          onClick={() => void actions.addRow()}
          className="inline-flex items-center gap-1.5 rounded-sm border border-dashed border-(--ll-line) px-3 py-1 font-hand text-xs font-semibold text-ink-soft transition-colors hover:border-ink hover:bg-hi-select hover:text-ink"
        >
          <Icon name="plus" size={13} />
          <span>New Row</span>
        </button>
        <span className="font-mono text-[11px] text-ink-muted">
          Click any column header to edit, sort, or change type
        </span>
      </div>
    </div>
  )
}
