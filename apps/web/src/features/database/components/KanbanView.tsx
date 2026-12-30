import * as React from "react"

import type { DatabaseRowGroup, DbCellValue, DbColumn, DbRow } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Progress } from "@/components/ui/progress"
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
  resolveKanbanGroupColumn,
  resolveOptionColor,
  stickyColorForOption,
} from "../utils"
import { BlobImage } from "./BlobImage"

export interface KanbanViewProps {
  actions: DatabaseActions
  compact?: boolean
}

export function KanbanView({ actions, compact = false }: KanbanViewProps) {
  const { database, activeView, visibleColumns, groups, workspaceId } = actions
  const groupColumn = resolveKanbanGroupColumn(database, activeView)

  const [draggedRowId, setDraggedRowId] = React.useState<string | null>(null)
  const [dragOverLaneKey, setDragOverLaneKey] = React.useState<string | null>(null)
  const [addingLaneKey, setAddingLaneKey] = React.useState<string | null>(null)
  const [newCardTitle, setNewCardTitle] = React.useState("")

  const titleColumn = getTitleColumn(database.columns)

  // Ensure an Unassigned lane is always present when hideEmpty is false
  const lanes: DatabaseRowGroup[] = React.useMemo(() => {
    const normalized = groups.map((g) => ({
      ...g,
      label:
        g.key === "__no_status__" || g.key === "__empty__" ? "Unassigned" : g.label,
    }))
    const hasUnassigned = normalized.some(
      (g) => g.key === "__no_status__" || g.key === "__empty__",
    )
    if (!hasUnassigned && !activeView.groupBy?.hideEmpty) {
      normalized.push({ key: "__no_status__", label: "Unassigned", rows: [] })
    }
    return normalized
  }, [groups, activeView.groupBy?.hideEmpty])

  if (!groupColumn) {
    return (
      <Paper stock="slip" tilt={false} className="flex flex-col items-center gap-3 p-8 text-center">
        <Icon name="layout-dashboard" size={28} className="text-ink-you" />
        <div className="font-script text-xl font-bold text-ink">
          Choose a grouping property for Kanban
        </div>
        <p className="max-w-sm text-sm text-ink-muted">
          Kanban boards group cards by a Select, Multi-Select, or Checkbox property.
        </p>
        <Button
          type="button"
          size="sm"
          onClick={() => void actions.ensureStatusColumn()}
        >
          <Icon name="plus" size={14} />
          <span>Add Status Property</span>
        </Button>
      </Paper>
    )
  }

  const moveRowToLane = async (row: DbRow, targetLaneKey: string) => {
    const targetLane = lanes.find((l) => l.key === targetLaneKey)
    if (targetLane?.rows.some((r) => r.id === row.id)) return
    const prevCell = getEffectiveCell(row, groupColumn)
    const nextValue = buildCellValueForGroupKey(groupColumn, targetLaneKey, prevCell)
    await actions.updateCell(row.id, groupColumn.id, nextValue)
  }

  const handleAddCard = async (laneKey: string) => {
    const trimmed = newCardTitle.trim()
    if (!trimmed) {
      setAddingLaneKey(null)
      return
    }
    const cells: Record<string, DbCellValue> = {
      [groupColumn.id]: buildCellValueForGroupKey(groupColumn, laneKey),
    }
    if (titleColumn) {
      cells[titleColumn.id] = { type: "text", value: trimmed }
    }
    setNewCardTitle("")
    setAddingLaneKey(null)
    await actions.addRow(cells)
  }

  const cardDisplayColumns = visibleColumns.filter(
    (c) =>
      c.id !== titleColumn?.id &&
      c.id !== groupColumn.id &&
      c.columnType.type !== "createdTime" &&
      c.columnType.type !== "updatedTime",
  )

  return (
    <div
      data-testid="db-kanban-view"
      className="flex gap-4 overflow-x-auto pb-3 pt-1"
    >
      {lanes.map((lane, laneIdx) => {
        const opt = findOptionByIdOrLabel(groupColumn, lane.key)
        const isOver = dragOverLaneKey === lane.key
        const accentColor = opt
          ? resolveOptionColor(opt.color)
          : lane.key === "true"
            ? "var(--ll-green)"
            : lane.key === "false"
              ? "var(--ll-tangerine)"
              : "var(--ll-pencil-mark)"
        const stickyTone = stickyColorForOption(opt?.color, laneIdx)
        const prevLane = laneIdx > 0 ? lanes[laneIdx - 1] : null
        const nextLane = laneIdx < lanes.length - 1 ? lanes[laneIdx + 1] : null

        return (
          <Paper
            key={lane.key}
            stock="pad"
            rules="none"
            tilt={false}
            data-testid={`kanban-lane-${lane.key}`}
            onDragOver={(e) => {
              e.preventDefault()
              e.dataTransfer.dropEffect = "move"
              if (dragOverLaneKey !== lane.key) setDragOverLaneKey(lane.key)
            }}
            onDragLeave={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node | null)) {
                setDragOverLaneKey(null)
              }
            }}
            onDrop={(e) => {
              e.preventDefault()
              const droppedId = e.dataTransfer.getData("text/plain") || draggedRowId
              setDragOverLaneKey(null)
              setDraggedRowId(null)
              if (!droppedId) return
              const row = database.rows.find((r) => r.id === droppedId)
              if (row) {
                void moveRowToLane(row, lane.key)
              }
            }}
            className={cn(
              "flex shrink-0 flex-col gap-2.5 p-3 transition-shadow",
              compact ? "w-64" : "w-72",
              isOver && "ring-2 ring-ink-you ring-offset-2 ring-offset-paper",
            )}
          >
            {/* Lane Header */}
            <div className="flex items-center justify-between gap-2 border-b border-(--ll-line-soft) pb-2">
              <div className="flex min-w-0 items-center gap-2">
                {opt ? (
                  <span
                    className="inline-flex max-w-40 items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-bold"
                    style={optionChipStyle(opt.color)}
                  >
                    <span
                      className="size-2 shrink-0 rounded-full"
                      style={{ backgroundColor: accentColor }}
                    />
                    <span className="truncate">{lane.label}</span>
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-(--ll-line) bg-slip px-2.5 py-0.5 text-xs font-bold text-ink-soft">
                    <span
                      className="size-2 shrink-0 rounded-full"
                      style={{ backgroundColor: accentColor }}
                    />
                    <span className="truncate">{lane.label}</span>
                  </span>
                )}
                <Badge variant="outline" size="sm" className="ll-num font-mono">
                  {lane.rows.length}
                </Badge>
              </div>

              <button
                type="button"
                aria-label={`Add card to ${lane.label}`}
                onClick={() => {
                  setAddingLaneKey(lane.key)
                  setNewCardTitle("")
                }}
                className="rounded-sm p-1 text-ink-muted hover:bg-hi-select hover:text-ink"
              >
                <Icon name="plus" size={14} />
              </button>
            </div>

            {/* Cards Stack */}
            <div className="flex min-h-20 flex-col gap-2.5">
              {lane.rows.map((row) => (
                <KanbanCard
                  key={row.id}
                  workspaceId={workspaceId}
                  row={row}
                  title={getRowTitle(row, database.columns)}
                  displayColumns={cardDisplayColumns}
                  accentColor={accentColor}
                  stickyTone={stickyTone}
                  prevLane={prevLane}
                  nextLane={nextLane}
                  isDragging={draggedRowId === row.id}
                  onDragStart={(e) => {
                    setDraggedRowId(row.id)
                    e.dataTransfer.setData("text/plain", row.id)
                    e.dataTransfer.effectAllowed = "move"
                  }}
                  onDragEnd={() => {
                    setDraggedRowId(null)
                    setDragOverLaneKey(null)
                  }}
                  onMoveLeft={() => {
                    if (prevLane) void moveRowToLane(row, prevLane.key)
                  }}
                  onMoveRight={() => {
                    if (nextLane) void moveRowToLane(row, nextLane.key)
                  }}
                  onOpenDetail={() => actions.openRowDetail(row.id)}
                  onToggleCheckbox={(colId, checked) =>
                    void actions.updateCell(row.id, colId, { type: "checkbox", value: checked })
                  }
                />
              ))}

              {lane.rows.length === 0 && addingLaneKey !== lane.key ? (
                <div className="rounded-sm border border-dashed border-(--ll-line-soft) px-3 py-5 text-center text-xs text-ink-muted">
                  Drop a card here
                </div>
              ) : null}
            </div>

            {/* Inline + Add Card */}
            {addingLaneKey === lane.key ? (
              <Paper stock="card" tilt={false} className="flex flex-col gap-2 p-2.5">
                <input
                  type="text"
                  value={newCardTitle}
                  onChange={(e) => setNewCardTitle(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault()
                      void handleAddCard(lane.key)
                    } else if (e.key === "Escape") {
                      setAddingLaneKey(null)
                    }
                  }}
                  placeholder="Card title..."
                  aria-label={`New card in ${lane.label}`}
                  data-testid={`kanban-add-input-${lane.key}`}
                  autoFocus
                  className="w-full bg-transparent font-hand text-sm font-bold text-ink outline-none placeholder:text-pencil-text"
                />
                <div className="flex items-center justify-end gap-1.5">
                  <Button
                    type="button"
                    size="xs"
                    variant="ghost"
                    onClick={() => setAddingLaneKey(null)}
                  >
                    Cancel
                  </Button>
                  <Button
                    type="button"
                    size="xs"
                    data-testid={`kanban-add-submit-${lane.key}`}
                    onClick={() => void handleAddCard(lane.key)}
                  >
                    Add
                  </Button>
                </div>
              </Paper>
            ) : (
              <button
                type="button"
                data-testid={`kanban-add-card-${lane.key}`}
                onClick={() => {
                  setAddingLaneKey(lane.key)
                  setNewCardTitle("")
                }}
                className="mt-auto flex items-center gap-1.5 rounded-sm border border-dashed border-(--ll-line-soft) px-2.5 py-1.5 font-hand text-xs font-semibold text-ink-soft transition-colors hover:border-ink hover:bg-hi-select hover:text-ink"
              >
                <Icon name="plus" size={13} />
                <span>Add Card</span>
              </button>
            )}
          </Paper>
        )
      })}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Tactile Looseleaf Sticky / Index Card
// -----------------------------------------------------------------------------

interface KanbanCardProps {
  workspaceId: string
  row: DbRow
  title: string
  displayColumns: DbColumn[]
  accentColor: string
  stickyTone: "yellow" | "green" | "orange" | "pink" | "blue"
  prevLane: DatabaseRowGroup | null
  nextLane: DatabaseRowGroup | null
  isDragging: boolean
  onDragStart: (e: React.DragEvent<HTMLDivElement>) => void
  onDragEnd: () => void
  onMoveLeft: () => void
  onMoveRight: () => void
  onOpenDetail: () => void
  onToggleCheckbox: (colId: string, checked: boolean) => void
}

function KanbanCard({
  workspaceId,
  row,
  title,
  displayColumns,
  accentColor,
  stickyTone,
  prevLane,
  nextLane,
  isDragging,
  onDragStart,
  onDragEnd,
  onMoveLeft,
  onMoveRight,
  onOpenDetail,
  onToggleCheckbox,
}: KanbanCardProps) {
  const imageCol = displayColumns.find((c) => c.columnType.type === "image")
  const imageCell = imageCol ? getEffectiveCell(row, imageCol) : null
  const checkboxCol = displayColumns.find((c) => c.columnType.type === "checkbox")
  const checkboxCell = checkboxCol ? getEffectiveCell(row, checkboxCol) : null
  const isChecked = checkboxCell?.type === "checkbox" && checkboxCell.value

  const progressCol = displayColumns.find((c) => c.columnType.type === "progress")
  const progressCell = progressCol ? getEffectiveCell(row, progressCol) : null

  return (
    <div
      draggable
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      data-testid={`kanban-card-${row.id}`}
      className={cn(
        "group/card cursor-grab active:cursor-grabbing",
        isDragging && "opacity-45",
      )}
    >
      <Paper
        stock={isChecked ? "sticky-green" : `sticky-${stickyTone}`}
        rules="none"
        tilt={false}
        className="flex flex-col gap-2 border border-(--ll-line-soft)/70 p-3 transition-transform hover:-translate-y-0.5"
        style={{ borderInlineStartWidth: 4, borderInlineStartColor: accentColor }}
      >
        {/* Optional Cover Image */}
        {imageCell?.type === "image" && imageCell.value.blobHash ? (
          <BlobImage
            workspaceId={workspaceId}
            blobHash={imageCell.value.blobHash}
            alt={imageCell.value.alt}
            className="h-24 w-full rounded-sm border border-(--ll-line-soft)"
          />
        ) : null}

        {/* Title Row + Checkbox */}
        <div className="flex items-start gap-2">
          {checkboxCol ? (
            <div className="pt-0.5" onClick={(e) => e.stopPropagation()}>
              <Checkbox
                checked={isChecked}
                onCheckedChange={(v) => onToggleCheckbox(checkboxCol.id, v === true)}
                aria-label={checkboxCol.name}
              />
            </div>
          ) : null}

          <button
            type="button"
            onClick={onOpenDetail}
            className={cn(
              "min-w-0 flex-1 text-start font-script text-lg leading-snug font-bold text-ink hover:underline",
              isChecked && "line-through opacity-75",
            )}
          >
            {title}
          </button>

          <button
            type="button"
            aria-label="Inspect card details"
            onClick={onOpenDetail}
            className="shrink-0 rounded-sm p-1 text-ink-soft opacity-60 hover:bg-paper/60 hover:text-ink group-hover/card:opacity-100"
          >
            <Icon name="arrow-up-right" size={13} />
          </button>
        </div>

        {/* Progress Bar */}
        {progressCell?.type === "progress" ? (
          <div className="flex items-center gap-2">
            <Progress
              value={progressCell.value}
              size="sm"
              tone={progressCell.value >= 100 ? "green" : "blue"}
              className="flex-1"
            />
            <span className="ll-num font-mono text-[11px] font-bold text-ink-soft">
              {progressCell.value}%
            </span>
          </div>
        ) : null}

        {/* Tags, Dates, Numbers, Text Snippets */}
        <div className="flex flex-wrap items-center gap-1.5">
          {displayColumns.map((col) => {
            if (
              col.id === imageCol?.id ||
              col.id === checkboxCol?.id ||
              col.id === progressCol?.id
            ) {
              return null
            }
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
                  {opt?.label ?? cell.value}
                </span>
              )
            }
            if (cell.type === "multiSelect" && cell.value.length > 0) {
              return cell.value.map((id) => {
                const opt = findOptionByIdOrLabel(col, id)
                return (
                  <span
                    key={`${col.id}-${id}`}
                    className="inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-semibold"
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
                  className="ll-num inline-flex items-center gap-1 rounded-sm bg-paper/75 px-1.5 py-0.5 font-mono text-[11px] text-ink-soft"
                >
                  <Icon name="calendar" size={11} className="text-ink-you" />
                  <span>{formatIsoDateShort(cell.value.start)}</span>
                </span>
              )
            }
            if (cell.type === "number" && col.columnType.type === "number") {
              return (
                <span
                  key={col.id}
                  className="ll-num inline-flex items-center rounded-sm bg-paper/75 px-1.5 py-0.5 font-mono text-[11px] font-semibold text-ink"
                >
                  {formatNumberValue(cell.value, col.columnType.format)}
                </span>
              )
            }
            if (cell.type === "text" && cell.value.trim()) {
              return (
                <span
                  key={col.id}
                  className="line-clamp-2 w-full text-xs text-ink-soft"
                >
                  {cell.value}
                </span>
              )
            }
            if (cell.type === "link" && cell.value.url) {
              return (
                <span
                  key={col.id}
                  className="inline-flex max-w-full items-center gap-1 rounded-sm bg-paper/70 px-1.5 py-0.5 text-[11px] text-link"
                >
                  <Icon name="link" size={10} />
                  <span className="truncate">{cell.value.title || cell.value.url}</span>
                </span>
              )
            }
            return null
          })}
        </div>

        {/* Accessible Keyboard & Click Left/Right Move Controls */}
        <div className="flex items-center justify-between border-t border-(--ll-line-soft)/50 pt-1.5 text-[11px] text-ink-soft">
          <button
            type="button"
            disabled={!prevLane}
            onClick={onMoveLeft}
            aria-label={prevLane ? `Move card to ${prevLane.label}` : "Already in first column"}
            data-testid={`kanban-move-left-${row.id}`}
            className="inline-flex items-center gap-1 rounded-sm px-1.5 py-0.5 font-semibold hover:bg-paper/75 hover:text-ink disabled:pointer-events-none disabled:opacity-30"
          >
            <Icon name="arrow-left" size={11} />
            <span className="max-w-20 truncate">{prevLane ? prevLane.label : "Prev"}</span>
          </button>

          <button
            type="button"
            disabled={!nextLane}
            onClick={onMoveRight}
            aria-label={nextLane ? `Move card to ${nextLane.label}` : "Already in last column"}
            data-testid={`kanban-move-right-${row.id}`}
            className="inline-flex items-center gap-1 rounded-sm px-1.5 py-0.5 font-semibold hover:bg-paper/75 hover:text-ink disabled:pointer-events-none disabled:opacity-30"
          >
            <span className="max-w-20 truncate">{nextLane ? nextLane.label : "Next"}</span>
            <Icon name="arrow-right" size={11} />
          </button>
        </div>
      </Paper>
    </div>
  )
}
