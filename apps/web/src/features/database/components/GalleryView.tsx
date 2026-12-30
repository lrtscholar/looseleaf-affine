import * as React from "react"

import type { DbCellValue, DbColumn, DbRow } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Checkbox } from "@/components/ui/checkbox"
import { Icon } from "@/components/ui/icon"
import {
  IndexCard,
  IndexCardContent,
  IndexCardFooter,
  IndexCardHeader,
  IndexCardTitle,
} from "@/components/ui/index-card"
import { Progress } from "@/components/ui/progress"
import { cn } from "@/lib/utils"
import type { DatabaseActions } from "../types"
import {
  COLUMN_TYPE_MAP,
  buildCellValueForGroupKey,
  findOptionByIdOrLabel,
  formatIsoDateShort,
  formatIsoTimestamp,
  formatNumberValue,
  getEffectiveCell,
  getRowTitle,
  getTitleColumn,
  optionChipStyle,
  resolveGalleryCoverColumn,
  resolveOptionColor,
} from "../utils"
import { BlobImage } from "./BlobImage"

export interface GalleryViewProps {
  actions: DatabaseActions
  compact?: boolean
}

export function GalleryView({ actions, compact = false }: GalleryViewProps) {
  const { database, activeView, visibleColumns, groups, workspaceId } = actions
  const titleColumn = getTitleColumn(database.columns)
  const coverColumn = resolveGalleryCoverColumn(database, activeView)
  const statusColumn = database.columns.find((c) => c.columnType.type === "select")
  const groupColumn = activeView.groupBy
    ? database.columns.find((c) => c.id === activeView.groupBy?.columnId)
    : undefined

  const propertyColumns = visibleColumns.filter(
    (c) => c.id !== titleColumn?.id && c.id !== coverColumn?.id,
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

  const renderCard = (row: DbRow) => {
    const title = getRowTitle(row, database.columns)
    const coverCell = coverColumn ? getEffectiveCell(row, coverColumn) : null
    const hasCoverImage = coverCell?.type === "image" && Boolean(coverCell.value.blobHash)
    const statusCell = statusColumn ? getEffectiveCell(row, statusColumn) : null
    const statusOpt =
      statusColumn && statusCell?.type === "select" && statusCell.value
        ? findOptionByIdOrLabel(statusColumn, statusCell.value)
        : undefined
    const accentColor = statusOpt ? resolveOptionColor(statusOpt.color) : "var(--ll-rule-blue)"

    return (
      <IndexCard
        key={row.id}
        tilt={false}
        data-testid={`db-gallery-card-${row.id}`}
        onClick={() => actions.openRowDetail(row.id)}
        className="group/gcard min-h-52 max-w-none cursor-pointer px-4 pb-4 transition-transform hover:-translate-y-0.5"
      >
        {/* Cover Image or Stationery Accent Strip */}
        {hasCoverImage && coverCell.type === "image" ? (
          <div className="-mx-4 mb-2 h-32 overflow-hidden border-b border-(--ll-line-soft)">
            <BlobImage
              workspaceId={workspaceId}
              blobHash={coverCell.value.blobHash}
              alt={coverCell.value.alt || title}
              className="size-full"
            />
          </div>
        ) : (
          <div
            aria-hidden="true"
            className="-mx-4 mb-1 h-2.5 border-b border-(--ll-line-soft)/60"
            style={{
              background: `linear-gradient(90deg, color-mix(in srgb, ${accentColor} 45%, var(--ll-card)), color-mix(in srgb, ${accentColor} 16%, var(--ll-card)))`,
            }}
          />
        )}

        <IndexCardHeader className="h-auto min-h-9 items-center pt-1 pb-1.5">
          <IndexCardTitle className="text-xl leading-snug text-ink">
            {title}
          </IndexCardTitle>
          <button
            type="button"
            aria-label={`Open ${title}`}
            onClick={(e) => {
              e.stopPropagation()
              actions.openRowDetail(row.id)
            }}
            className="shrink-0 rounded-sm p-1 text-ink-muted opacity-65 hover:bg-hi-select hover:text-ink group-hover/gcard:opacity-100"
          >
            <Icon name="arrow-up-right" size={14} />
          </button>
        </IndexCardHeader>

        <IndexCardContent className="flex flex-col gap-2 pt-1.5 text-sm leading-snug">
          {propertyColumns.map((col) => (
            <GalleryPropertyRow
              key={col.id}
              row={row}
              column={col}
              onToggleCheckbox={(checked) =>
                void actions.updateCell(row.id, col.id, { type: "checkbox", value: checked })
              }
            />
          ))}
        </IndexCardContent>

        <IndexCardFooter className="pt-2 text-xs leading-normal">
          <span className="ll-num font-mono text-[11px] text-ink-muted">
            {formatIsoTimestamp(row.updatedAt)}
          </span>
          {row.docId ? (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation()
                void actions.openRowDoc(row)
              }}
              className="inline-flex items-center gap-1 font-semibold text-ink-you hover:underline"
            >
              <Icon name="book-open" size={12} />
              <span>Page</span>
            </button>
          ) : null}
        </IndexCardFooter>
      </IndexCard>
    )
  }

  const gridClass = cn(
    "grid gap-4",
    compact
      ? "grid-cols-1 sm:grid-cols-2"
      : "grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4",
  )

  return (
    <div data-testid="db-gallery-view" className="flex flex-col gap-5 pt-1">
      {groupColumn ? (
        groups.map((group) => (
          <section key={group.key} className="flex flex-col gap-2.5">
            <div className="flex items-center gap-2 border-b border-(--ll-line-soft) pb-1.5">
              <span className="font-script text-lg font-bold text-ink">{group.label}</span>
              <Badge variant="outline" size="sm" className="ll-num font-mono">
                {group.rows.length}
              </Badge>
            </div>
            <div className={gridClass}>
              {group.rows.map(renderCard)}
              <button
                type="button"
                onClick={() => void handleAddInGroup(group.key)}
                className="flex min-h-40 flex-col items-center justify-center gap-2 rounded-sm border-2 border-dashed border-(--ll-line) bg-paper/45 p-4 font-hand text-sm font-semibold text-ink-soft transition-colors hover:border-ink hover:bg-hi-select/40 hover:text-ink"
              >
                <Icon name="plus" size={18} />
                <span>Add to {group.label}</span>
              </button>
            </div>
          </section>
        ))
      ) : (
        <div className={gridClass}>
          {(groups[0]?.rows ?? []).map(renderCard)}
          <button
            type="button"
            data-testid="db-gallery-add-row"
            onClick={() => void handleAddInGroup()}
            className="flex min-h-52 flex-col items-center justify-center gap-2 rounded-sm border-2 border-dashed border-(--ll-line) bg-paper/45 p-6 font-hand text-sm font-semibold text-ink-soft transition-colors hover:border-ink hover:bg-hi-select/40 hover:text-ink"
          >
            <Icon name="plus" size={20} />
            <span>New Card</span>
          </button>
        </div>
      )}
    </div>
  )
}

function GalleryPropertyRow({
  row,
  column,
  onToggleCheckbox,
}: {
  row: DbRow
  column: DbColumn
  onToggleCheckbox: (checked: boolean) => void
}) {
  const cell = getEffectiveCell(row, column)
  if (cell.type === "empty" && column.columnType.type !== "checkbox") return null

  const meta = COLUMN_TYPE_MAP[column.columnType.type]

  return (
    <div className="flex items-center justify-between gap-2 text-xs">
      <span className="inline-flex shrink-0 items-center gap-1 text-ink-muted">
        <Icon name={meta.icon} size={11} />
        <span className="max-w-20 truncate">{column.name}</span>
      </span>

      <div className="flex min-w-0 items-center justify-end gap-1">
        {cell.type === "checkbox" || column.columnType.type === "checkbox" ? (
          <div onClick={(e) => e.stopPropagation()}>
            <Checkbox
              checked={cell.type === "checkbox" ? cell.value : false}
              onCheckedChange={(v) => onToggleCheckbox(v === true)}
              aria-label={column.name}
            />
          </div>
        ) : cell.type === "select" && cell.value ? (
          (() => {
            const opt = findOptionByIdOrLabel(column, cell.value)
            return (
              <span
                className="inline-flex max-w-32 items-center truncate rounded-full border px-2 py-0.5 text-[11px] font-semibold"
                style={optionChipStyle(opt?.color)}
              >
                {opt?.label ?? cell.value}
              </span>
            )
          })()
        ) : cell.type === "multiSelect" ? (
          <div className="flex flex-wrap justify-end gap-1">
            {cell.value.slice(0, 3).map((id) => {
              const opt = findOptionByIdOrLabel(column, id)
              return (
                <span
                  key={id}
                  className="inline-flex rounded-full border px-1.5 py-0.5 text-[10px] font-semibold"
                  style={optionChipStyle(opt?.color)}
                >
                  {opt?.label ?? id}
                </span>
              )
            })}
          </div>
        ) : cell.type === "progress" ? (
          <div className="flex w-24 items-center gap-1.5">
            <Progress value={cell.value} size="sm" className="flex-1" />
            <span className="ll-num font-mono text-[11px] text-ink">{cell.value}%</span>
          </div>
        ) : cell.type === "number" && column.columnType.type === "number" ? (
          <span className="ll-num font-mono text-xs font-semibold text-ink">
            {formatNumberValue(cell.value, column.columnType.format)}
          </span>
        ) : cell.type === "date" && cell.value.start ? (
          <span className="ll-num font-mono text-[11px] text-ink">
            {formatIsoDateShort(cell.value.start)}
          </span>
        ) : cell.type === "link" && cell.value.url ? (
          <span className="truncate text-link">{cell.value.title || cell.value.url}</span>
        ) : cell.type === "text" ? (
          <span className="truncate text-ink">{cell.value}</span>
        ) : cell.type === "timestamp" ? (
          <span className="ll-num font-mono text-[10px] text-ink-muted">
            {formatIsoTimestamp(cell.value)}
          </span>
        ) : null}
      </div>
    </div>
  )
}
