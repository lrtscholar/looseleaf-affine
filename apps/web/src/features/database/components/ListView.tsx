import * as React from "react"

import type { DbCellValue, DbRow } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Checkbox } from "@/components/ui/checkbox"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import type { DatabaseActions } from "../types"
import {
  buildCellValueForGroupKey,
  findOptionByIdOrLabel,
  formatIsoDateShort,
  formatNumberValue,
  getEffectiveCell,
  getRowTitle,
  getTitleColumn,
  optionChipStyle,
  resolveOptionColor,
} from "../utils"

export interface ListViewProps {
  actions: DatabaseActions
}

export function ListView({ actions }: ListViewProps) {
  const { database, activeView, visibleColumns, groups } = actions
  const [collapsedGroups, setCollapsedGroups] = React.useState<Record<string, boolean>>({})

  const titleColumn = getTitleColumn(database.columns)
  const checkboxColumn = visibleColumns.find((c) => c.columnType.type === "checkbox")
  const groupColumn = activeView.groupBy
    ? database.columns.find((c) => c.id === activeView.groupBy?.columnId)
    : undefined

  const metaColumns = visibleColumns.filter(
    (c) =>
      c.id !== titleColumn?.id &&
      c.id !== checkboxColumn?.id &&
      c.columnType.type !== "createdTime" &&
      c.columnType.type !== "updatedTime" &&
      c.columnType.type !== "image",
  )

  const handleAddInGroup = async (groupKey?: string) => {
    if (groupColumn && groupKey) {
      const cells: Record<string, DbCellValue> = {
        [groupColumn.id]: buildCellValueForGroupKey(groupColumn, groupKey),
      }
      await actions.addRow(cells)
    } else {
      await actions.addRow()
    }
  }

  const renderRow = (row: DbRow) => {
    const title = getRowTitle(row, database.columns)
    const cbCell = checkboxColumn ? getEffectiveCell(row, checkboxColumn) : null
    const checked = cbCell?.type === "checkbox" && cbCell.value

    return (
      <div
        key={row.id}
        data-testid={`db-list-row-${row.id}`}
        onClick={() => actions.openRowDetail(row.id)}
        className="group/lrow flex cursor-pointer items-center justify-between gap-3 border-b border-(--ll-line-soft)/75 px-3 py-2 transition-colors last:border-b-0 hover:bg-hi-select/35"
      >
        <div className="flex min-w-0 flex-1 items-center gap-2.5">
          {checkboxColumn ? (
            <div onClick={(e) => e.stopPropagation()}>
              <Checkbox
                checked={checked}
                onCheckedChange={(v) =>
                  void actions.updateCell(row.id, checkboxColumn.id, {
                    type: "checkbox",
                    value: v === true,
                  })
                }
                aria-label={checkboxColumn.name}
              />
            </div>
          ) : (
            <Icon name="file-text" size={14} className="shrink-0 text-ink-muted" />
          )}

          <span
            className={cn(
              "truncate font-hand text-[15px] font-bold text-ink",
              checked && "text-ink-muted line-through",
            )}
          >
            {title}
          </span>
        </div>

        <div className="flex shrink-0 flex-wrap items-center justify-end gap-1.5">
          {metaColumns.slice(0, 4).map((col) => {
            const cell = getEffectiveCell(row, col)
            if (cell.type === "empty") return null

            if (cell.type === "select" && cell.value) {
              const opt = findOptionByIdOrLabel(col, cell.value)
              return (
                <span
                  key={col.id}
                  className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-semibold"
                  style={optionChipStyle(opt?.color)}
                >
                  <span
                    className="size-1.5 rounded-full"
                    style={{ backgroundColor: resolveOptionColor(opt?.color) }}
                  />
                  <span>{opt?.label ?? cell.value}</span>
                </span>
              )
            }
            if (cell.type === "multiSelect" && cell.value.length > 0) {
              return cell.value.slice(0, 2).map((id) => {
                const opt = findOptionByIdOrLabel(col, id)
                return (
                  <span
                    key={`${col.id}-${id}`}
                    className="inline-flex rounded-full border px-2 py-0.5 text-[11px] font-semibold"
                    style={optionChipStyle(opt?.color)}
                  >
                    {opt?.label ?? id}
                  </span>
                )
              })
            }
            if (cell.type === "date" && cell.value.start) {
              return (
                <span
                  key={col.id}
                  className="ll-num inline-flex items-center gap-1 font-mono text-xs text-ink-soft"
                >
                  <Icon name="calendar" size={11} className="text-ink-you" />
                  <span>{formatIsoDateShort(cell.value.start)}</span>
                </span>
              )
            }
            if (cell.type === "progress") {
              return (
                <span
                  key={col.id}
                  className="ll-num rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 py-0.5 font-mono text-[11px] font-semibold text-ink-soft"
                >
                  {cell.value}%
                </span>
              )
            }
            if (cell.type === "number" && col.columnType.type === "number") {
              return (
                <span
                  key={col.id}
                  className="ll-num font-mono text-xs font-semibold text-ink-soft"
                >
                  {formatNumberValue(cell.value, col.columnType.format)}
                </span>
              )
            }
            return null
          })}

          {row.docId ? (
            <button
              type="button"
              aria-label="Open linked page"
              onClick={(e) => {
                e.stopPropagation()
                void actions.openRowDoc(row)
              }}
              className="rounded-sm p-1 text-ink-you hover:bg-hi-select"
            >
              <Icon name="book-open" size={13} />
            </button>
          ) : null}

          <button
            type="button"
            aria-label="Open row detail drawer"
            onClick={(e) => {
              e.stopPropagation()
              actions.openRowDetail(row.id)
            }}
            className="rounded-sm p-1 text-ink-muted opacity-65 hover:bg-paper hover:text-ink group-hover/lrow:opacity-100"
          >
            <Icon name="arrow-up-right" size={13} />
          </button>
        </div>
      </div>
    )
  }

  return (
    <div data-testid="db-list-view" className="flex flex-col gap-3 pt-1">
      {groupColumn ? (
        groups.map((group) => {
          const collapsed = Boolean(collapsedGroups[group.key])
          return (
            <Paper
              key={group.key}
              stock="slip"
              rules="none"
              tilt={false}
              className="overflow-hidden border border-(--ll-line-soft)"
            >
              <div className="flex items-center justify-between border-b border-(--ll-line-soft) bg-paper-shade/55 px-3 py-1.5">
                <button
                  type="button"
                  onClick={() =>
                    setCollapsedGroups((p) => ({ ...p, [group.key]: !p[group.key] }))
                  }
                  className="inline-flex items-center gap-2 font-hand text-xs font-bold text-ink"
                >
                  <Icon name={collapsed ? "chevron-right" : "chevron-down"} size={13} />
                  <span>{group.label}</span>
                  <Badge variant="outline" size="sm" className="ll-num font-mono">
                    {group.rows.length}
                  </Badge>
                </button>
                <button
                  type="button"
                  onClick={() => void handleAddInGroup(group.key)}
                  className="inline-flex items-center gap-1 rounded-sm px-2 py-0.5 text-xs font-semibold text-ink-soft hover:bg-hi-select hover:text-ink"
                >
                  <Icon name="plus" size={11} />
                  <span>Add</span>
                </button>
              </div>
              {!collapsed ? (
                <div>
                  {group.rows.length > 0 ? (
                    group.rows.map(renderRow)
                  ) : (
                    <div className="px-3 py-4 text-center text-xs text-ink-muted">
                      No items in this section
                    </div>
                  )}
                </div>
              ) : null}
            </Paper>
          )
        })
      ) : (
        <Paper
          stock="slip"
          rules="none"
          tilt={false}
          className="overflow-hidden border border-(--ll-line-soft)"
        >
          {(groups[0]?.rows ?? []).length > 0 ? (
            (groups[0]?.rows ?? []).map(renderRow)
          ) : (
            <div className="px-4 py-8 text-center text-sm text-ink-muted">
              No records yet. Add one below to get started.
            </div>
          )}
        </Paper>
      )}

      <div>
        <button
          type="button"
          data-testid="db-list-add-row"
          onClick={() => void handleAddInGroup()}
          className="inline-flex items-center gap-1.5 rounded-sm border border-dashed border-(--ll-line) px-3 py-1 font-hand text-xs font-semibold text-ink-soft transition-colors hover:border-ink hover:bg-hi-select hover:text-ink"
        >
          <Icon name="plus" size={13} />
          <span>New Item</span>
        </button>
      </div>
    </div>
  )
}
