import * as React from "react"

import type { DbColumn, DbColumnType, NumberFormat, SelectOption } from "@/api/types"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Separator } from "@/components/ui/separator"
import { cn } from "@/lib/utils"
import type { DbColumnKind } from "../types"
import {
  COLUMN_TYPE_LIST,
  COLUMN_TYPE_MAP,
  CURRENCY_OPTIONS,
  SELECT_COLOR_PALETTE,
  createLocalId,
  optionChipStyle,
  pickNextOptionColor,
  resolveOptionColor,
} from "../utils"

// -----------------------------------------------------------------------------
// Add Column Popover
// -----------------------------------------------------------------------------

interface AddColumnPopoverProps {
  onAddColumn: (name: string, columnType: DbColumnType) => Promise<void>
  trigger: React.ReactNode
  align?: "start" | "center" | "end"
}

export function AddColumnPopover({ onAddColumn, trigger, align = "end" }: AddColumnPopoverProps) {
  const [open, setOpen] = React.useState(false)
  const [kind, setKind] = React.useState<DbColumnKind>("text")
  const [name, setName] = React.useState("")
  const [numberFormat, setNumberFormat] = React.useState<NumberFormat>({ type: "plain" })
  const [submitting, setSubmitting] = React.useState(false)

  const handleSelectKind = (nextKind: DbColumnKind) => {
    setKind(nextKind)
    if (!name.trim()) {
      setName(COLUMN_TYPE_MAP[nextKind].defaultName)
    }
  }

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault()
    const meta = COLUMN_TYPE_MAP[kind]
    const finalName = name.trim() || meta.defaultName
    let colType: DbColumnType = meta.createDefaultType()
    if (colType.type === "number") {
      colType = { type: "number", format: numberFormat }
    }
    setSubmitting(true)
    try {
      await onAddColumn(finalName, colType)
      setName("")
      setKind("text")
      setNumberFormat({ type: "plain" })
      setOpen(false)
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>{trigger}</PopoverTrigger>
      <PopoverContent align={align} className="w-80 p-3.5" data-testid="db-add-column-popover">
        <form onSubmit={handleSubmit} className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <span className="font-script text-lg leading-none font-bold text-ink">
              New Property
            </span>
            <span className="font-mono text-[11px] text-ink-muted">12 types</span>
          </div>

          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={COLUMN_TYPE_MAP[kind].defaultName}
            aria-label="Property name"
            data-testid="db-new-column-name"
            autoFocus
          />

          <div className="grid max-h-52 grid-cols-2 gap-1 overflow-y-auto pe-1">
            {COLUMN_TYPE_LIST.map((item) => {
              const selected = kind === item.type
              return (
                <button
                  key={item.type}
                  type="button"
                  data-testid={`db-col-type-${item.type}`}
                  onClick={() => handleSelectKind(item.type)}
                  className={cn(
                    "flex items-center gap-2 rounded-sm border px-2 py-1.5 text-start text-sm transition-colors",
                    selected
                      ? "border-ink bg-hi-select font-bold text-ink"
                      : "border-transparent text-ink-soft hover:border-(--ll-line-soft) hover:bg-paper-shade/60",
                  )}
                >
                  <Icon name={item.icon} size={14} className="shrink-0 text-ink-you" />
                  <span className="truncate">{item.label}</span>
                </button>
              )
            })}
          </div>

          {kind === "number" ? (
            <NumberFormatPicker value={numberFormat} onChange={setNumberFormat} />
          ) : null}

          <div className="flex items-center justify-end gap-2 pt-1">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => setOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              size="sm"
              disabled={submitting}
              data-testid="db-confirm-add-column"
            >
              <Icon name="plus" size={14} />
              <span>Add Property</span>
            </Button>
          </div>
        </form>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// Number Format Sub-Picker
// -----------------------------------------------------------------------------

interface NumberFormatPickerProps {
  value: NumberFormat
  onChange: (next: NumberFormat) => void
}

function NumberFormatPicker({ value, onChange }: NumberFormatPickerProps) {
  return (
    <div className="flex flex-col gap-1.5 rounded-sm border border-(--ll-line-soft) bg-paper/70 p-2">
      <span className="font-type text-xs font-semibold text-ink-muted">Number Format</span>
      <div className="flex gap-1">
        {(["plain", "percent", "currency"] as const).map((mode) => (
          <button
            key={mode}
            type="button"
            onClick={() => {
              if (mode === "plain") onChange({ type: "plain" })
              else if (mode === "percent") onChange({ type: "percent" })
              else onChange({ type: "currency", code: value.type === "currency" ? value.code : "USD" })
            }}
            className={cn(
              "flex-1 rounded-sm border px-2 py-1 text-xs font-semibold capitalize transition-colors",
              value.type === mode
                ? "border-ink bg-hi-select text-ink"
                : "border-(--ll-line-soft) bg-slip text-ink-soft hover:bg-paper-shade",
            )}
          >
            {mode}
          </button>
        ))}
      </div>
      {value.type === "currency" ? (
        <select
          aria-label="Currency"
          value={value.code}
          onChange={(e) => onChange({ type: "currency", code: e.target.value })}
          className="h-7 rounded-sm border border-(--ll-line) bg-slip px-2 font-hand text-xs text-ink"
        >
          {CURRENCY_OPTIONS.map((c) => (
            <option key={c.code} value={c.code}>
              {c.label}
            </option>
          ))}
        </select>
      ) : null}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Column Header Config Popover (Edit / Rename / Change Type / Sort / Delete)
// -----------------------------------------------------------------------------

interface ColumnHeaderMenuProps {
  column: DbColumn
  canDelete: boolean
  canMoveLeft: boolean
  canMoveRight: boolean
  onRename: (name: string) => Promise<void>
  onChangeColumn: (column: DbColumn) => Promise<void>
  onSort: (direction: "asc" | "desc") => Promise<void>
  onGroupBy: () => Promise<void>
  onHide: () => Promise<void>
  onMoveLeft: () => Promise<void>
  onMoveRight: () => Promise<void>
  onDelete: () => Promise<void>
  children: React.ReactNode
}

export function ColumnHeaderMenu({
  column,
  canDelete,
  canMoveLeft,
  canMoveRight,
  onRename,
  onChangeColumn,
  onSort,
  onGroupBy,
  onHide,
  onMoveLeft,
  onMoveRight,
  onDelete,
  children,
}: ColumnHeaderMenuProps) {
  const [open, setOpen] = React.useState(false)
  const [draftName, setDraftName] = React.useState(column.name)
  const [showTypePicker, setShowTypePicker] = React.useState(false)
  const [newOptLabel, setNewOptLabel] = React.useState("")

  React.useEffect(() => {
    setDraftName(column.name)
  }, [column.name, open])

  const commitName = async () => {
    const trimmed = draftName.trim()
    if (trimmed && trimmed !== column.name) {
      await onRename(trimmed)
    }
  }

  const handleTypeSwitch = async (nextKind: DbColumnKind) => {
    if (nextKind === column.columnType.type) {
      setShowTypePicker(false)
      return
    }
    let nextType: DbColumnType = COLUMN_TYPE_MAP[nextKind].createDefaultType()
    // Preserve options when converting between Select and MultiSelect
    if (
      (nextKind === "select" || nextKind === "multiSelect") &&
      (column.columnType.type === "select" || column.columnType.type === "multiSelect")
    ) {
      nextType = { type: nextKind, options: column.columnType.options }
    }
    await onChangeColumn({ ...column, columnType: nextType })
    setShowTypePicker(false)
  }

  const handleAddOption = async () => {
    const label = newOptLabel.trim()
    if (!label) return
    if (column.columnType.type !== "select" && column.columnType.type !== "multiSelect") return
    const existing = column.columnType.options
    const option: SelectOption = {
      id: createLocalId("opt"),
      label,
      color: pickNextOptionColor(existing.length),
    }
    await onChangeColumn({
      ...column,
      columnType: {
        ...column.columnType,
        options: [...existing, option],
      },
    })
    setNewOptLabel("")
  }

  const handleDeleteOption = async (optId: string) => {
    if (column.columnType.type !== "select" && column.columnType.type !== "multiSelect") return
    await onChangeColumn({
      ...column,
      columnType: {
        ...column.columnType,
        options: column.columnType.options.filter((o) => o.id !== optId),
      },
    })
  }

  const handleCycleOptionColor = async (optId: string) => {
    if (column.columnType.type !== "select" && column.columnType.type !== "multiSelect") return
    const nextOptions = column.columnType.options.map((o) => {
      if (o.id !== optId) return o
      const idx = SELECT_COLOR_PALETTE.findIndex((p) => p.id === o.color)
      const next = SELECT_COLOR_PALETTE[(idx + 1) % SELECT_COLOR_PALETTE.length]
      return { ...o, color: next.id }
    })
    await onChangeColumn({
      ...column,
      columnType: { ...column.columnType, options: nextOptions },
    })
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>{children}</PopoverTrigger>
      <PopoverContent align="start" className="w-72 p-3" data-testid={`db-col-menu-${column.id}`}>
        <div className="flex flex-col gap-2.5">
          <div className="flex items-center gap-1.5">
            <Input
              value={draftName}
              onChange={(e) => setDraftName(e.target.value)}
              onBlur={() => void commitName()}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault()
                  void commitName()
                }
              }}
              aria-label="Column name"
              className="h-8 text-sm"
            />
          </div>

          <div className="flex items-center justify-between gap-2 text-xs text-ink-muted">
            <span className="flex items-center gap-1.5">
              <Icon name={COLUMN_TYPE_MAP[column.columnType.type].icon} size={13} />
              <span>Type: {COLUMN_TYPE_MAP[column.columnType.type].label}</span>
            </span>
            {column.columnType.type !== "title" ? (
              <button
                type="button"
                onClick={() => setShowTypePicker((v) => !v)}
                className="font-semibold text-ink-you hover:underline"
              >
                {showTypePicker ? "Close" : "Change"}
              </button>
            ) : null}
          </div>

          {showTypePicker ? (
            <div className="grid max-h-44 grid-cols-2 gap-1 overflow-y-auto rounded-sm border border-(--ll-line-soft) bg-paper/70 p-1.5">
              {COLUMN_TYPE_LIST.filter((item) => item.type !== "title").map((item) => (
                <button
                  key={item.type}
                  type="button"
                  onClick={() => void handleTypeSwitch(item.type)}
                  className={cn(
                    "flex items-center gap-1.5 rounded-sm px-2 py-1 text-start text-xs transition-colors",
                    column.columnType.type === item.type
                      ? "bg-hi-select font-bold text-ink"
                      : "text-ink-soft hover:bg-paper-shade",
                  )}
                >
                  <Icon name={item.icon} size={12} />
                  <span className="truncate">{item.label}</span>
                </button>
              ))}
            </div>
          ) : null}

          {column.columnType.type === "number" ? (
            <NumberFormatPicker
              value={column.columnType.format}
              onChange={(fmt) =>
                void onChangeColumn({ ...column, columnType: { type: "number", format: fmt } })
              }
            />
          ) : null}

          {column.columnType.type === "select" || column.columnType.type === "multiSelect" ? (
            <div className="flex flex-col gap-1.5 rounded-sm border border-(--ll-line-soft) bg-paper/70 p-2">
              <span className="font-type text-xs font-semibold text-ink-muted">
                Options (click dot to cycle color)
              </span>
              <div className="flex max-h-28 flex-col gap-1 overflow-y-auto">
                {column.columnType.options.map((opt) => (
                  <div key={opt.id} className="flex items-center justify-between gap-1.5">
                    <span
                      className="inline-flex max-w-[175px] items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-semibold"
                      style={optionChipStyle(opt.color)}
                    >
                      <button
                        type="button"
                        title="Cycle color"
                        onClick={() => void handleCycleOptionColor(opt.id)}
                        className="size-2.5 shrink-0 cursor-pointer rounded-full border border-ink/30"
                        style={{ backgroundColor: resolveOptionColor(opt.color) }}
                      />
                      <span className="truncate">{opt.label}</span>
                    </span>
                    <button
                      type="button"
                      aria-label={`Remove option ${opt.label}`}
                      onClick={() => void handleDeleteOption(opt.id)}
                      className="rounded-sm p-0.5 text-ink-muted hover:bg-paper-shade hover:text-destructive"
                    >
                      <Icon name="x" size={12} />
                    </button>
                  </div>
                ))}
              </div>
              <div className="flex items-center gap-1">
                <input
                  value={newOptLabel}
                  onChange={(e) => setNewOptLabel(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.preventDefault()
                      void handleAddOption()
                    }
                  }}
                  placeholder="Add option..."
                  className="h-7 min-w-0 flex-1 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-hand text-xs text-ink outline-none focus:border-ink-you"
                />
                <Button
                  type="button"
                  size="icon-xs"
                  variant="outline"
                  onClick={() => void handleAddOption()}
                  aria-label="Add option"
                >
                  <Icon name="plus" size={12} />
                </Button>
              </div>
            </div>
          ) : null}

          <Separator />

          <div className="flex flex-col gap-0.5 text-sm">
            <button
              type="button"
              onClick={() => {
                void onSort("asc")
                setOpen(false)
              }}
              className="flex items-center gap-2 rounded-sm px-2 py-1 text-start text-ink hover:bg-hi-select"
            >
              <Icon name="arrow-up" size={14} />
              <span>Sort ascending</span>
            </button>
            <button
              type="button"
              onClick={() => {
                void onSort("desc")
                setOpen(false)
              }}
              className="flex items-center gap-2 rounded-sm px-2 py-1 text-start text-ink hover:bg-hi-select"
            >
              <Icon name="arrow-down" size={14} />
              <span>Sort descending</span>
            </button>
            <button
              type="button"
              onClick={() => {
                void onGroupBy()
                setOpen(false)
              }}
              className="flex items-center gap-2 rounded-sm px-2 py-1 text-start text-ink hover:bg-hi-select"
            >
              <Icon name="sliders-horizontal" size={14} />
              <span>Group by this property</span>
            </button>
            <div className="flex items-center gap-1 pt-0.5">
              <button
                type="button"
                disabled={!canMoveLeft}
                onClick={() => {
                  void onMoveLeft()
                  setOpen(false)
                }}
                className="flex flex-1 items-center justify-center gap-1 rounded-sm px-2 py-1 text-xs text-ink hover:bg-hi-select disabled:opacity-40"
              >
                <Icon name="arrow-left" size={12} />
                <span>Move left</span>
              </button>
              <button
                type="button"
                disabled={!canMoveRight}
                onClick={() => {
                  void onMoveRight()
                  setOpen(false)
                }}
                className="flex flex-1 items-center justify-center gap-1 rounded-sm px-2 py-1 text-xs text-ink hover:bg-hi-select disabled:opacity-40"
              >
                <span>Move right</span>
                <Icon name="arrow-right" size={12} />
              </button>
            </div>
            {column.columnType.type !== "title" ? (
              <button
                type="button"
                onClick={() => {
                  void onHide()
                  setOpen(false)
                }}
                className="flex items-center gap-2 rounded-sm px-2 py-1 text-start text-ink hover:bg-hi-select"
              >
                <Icon name="eye-off" size={14} />
                <span>Hide in view</span>
              </button>
            ) : null}
            {canDelete ? (
              <button
                type="button"
                data-testid={`db-delete-col-${column.id}`}
                onClick={() => {
                  void onDelete()
                  setOpen(false)
                }}
                className="flex items-center gap-2 rounded-sm px-2 py-1 text-start text-destructive hover:bg-destructive/10"
              >
                <Icon name="trash" size={14} />
                <span>Delete property</span>
              </button>
            ) : null}
          </div>
        </div>
      </PopoverContent>
    </Popover>
  )
}
