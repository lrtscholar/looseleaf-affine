import * as React from "react"
import { toast } from "sonner"

import { uploadBlob } from "@/api/client"
import type {
  DbCellValue,
  DbColumn,
  DbRow,
  SelectOption,
  WorkspaceId,
} from "@/api/types"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Icon } from "@/components/ui/icon"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Progress } from "@/components/ui/progress"
import { Slider } from "@/components/ui/slider"
import { cn } from "@/lib/utils"
import {
  SELECT_COLOR_PALETTE,
  createLocalId,
  findOptionByIdOrLabel,
  formatIsoDateShort,
  formatIsoTimestamp,
  formatNumberValue,
  getCellText,
  getColumnOptions,
  getEffectiveCell,
  optionChipStyle,
  pickNextOptionColor,
  resolveOptionColor,
  sanitizeExternalUrl,
  toIsoDateKey,
} from "../utils"
import { BlobImage } from "./BlobImage"

export interface CellEditorProps {
  workspaceId: WorkspaceId
  row: DbRow
  column: DbColumn
  variant?: "table" | "drawer"
  onChange: (value: DbCellValue) => Promise<void>
  onAddSelectOption: (columnId: string, option: SelectOption) => Promise<DbColumn | null>
  onOpenRowDetail?: () => void
  onOpenRowDoc?: () => void
}

export function CellEditor({
  workspaceId,
  row,
  column,
  variant = "table",
  onChange,
  onAddSelectOption,
  onOpenRowDetail,
  onOpenRowDoc,
}: CellEditorProps) {
  const cell = getEffectiveCell(row, column)

  switch (column.columnType.type) {
    case "title":
      return (
        <TitleCell
          row={row}
          value={getCellText(cell)}
          variant={variant}
          onCommit={(text) => onChange(text ? { type: "text", value: text } : { type: "empty" })}
          onOpenRowDetail={onOpenRowDetail}
          onOpenRowDoc={onOpenRowDoc}
        />
      )
    case "text":
      return (
        <TextCell
          value={getCellText(cell)}
          variant={variant}
          onCommit={(text) => onChange(text ? { type: "text", value: text } : { type: "empty" })}
        />
      )
    case "number":
      return (
        <NumberCell
          value={cell.type === "number" ? cell.value : null}
          format={column.columnType.format}
          variant={variant}
          onCommit={(num) =>
            onChange(num === null ? { type: "empty" } : { type: "number", value: num })
          }
        />
      )
    case "select":
      return (
        <SelectCell
          column={column}
          value={cell.type === "select" ? cell.value : cell.type === "text" && cell.value ? cell.value : null}
          variant={variant}
          onCommit={(optId) => onChange({ type: "select", value: optId })}
          onAddOption={(opt) => onAddSelectOption(column.id, opt)}
        />
      )
    case "multiSelect":
      return (
        <MultiSelectCell
          column={column}
          values={
            cell.type === "multiSelect"
              ? cell.value
              : cell.type === "select" && cell.value
                ? [cell.value]
                : []
          }
          variant={variant}
          onCommit={(ids) => onChange({ type: "multiSelect", value: ids })}
          onAddOption={(opt) => onAddSelectOption(column.id, opt)}
        />
      )
    case "checkbox":
      return (
        <div className={cn("flex items-center", variant === "table" ? "justify-center" : "gap-2")}>
          <Checkbox
            checked={cell.type === "checkbox" ? cell.value : false}
            onCheckedChange={(checked) =>
              void onChange({ type: "checkbox", value: checked === true })
            }
            aria-label={column.name}
          />
          {variant === "drawer" ? (
            <span className="text-sm text-ink-soft">
              {cell.type === "checkbox" && cell.value ? "Checked" : "Unchecked"}
            </span>
          ) : null}
        </div>
      )
    case "date":
      return (
        <DateCell
          value={cell.type === "date" ? cell.value : null}
          variant={variant}
          onCommit={(next) =>
            onChange(next ? { type: "date", value: next } : { type: "empty" })
          }
        />
      )
    case "progress":
      return (
        <ProgressCell
          value={cell.type === "progress" ? cell.value : cell.type === "number" ? Math.max(0, Math.min(100, Math.round(cell.value))) : 0}
          variant={variant}
          onCommit={(pct) =>
            onChange({ type: "progress", value: Math.max(0, Math.min(100, Math.round(pct))) })
          }
        />
      )
    case "link":
      return (
        <LinkCell
          value={cell.type === "link" ? cell.value : null}
          variant={variant}
          onCommit={(next) =>
            onChange(next ? { type: "link", value: next } : { type: "empty" })
          }
        />
      )
    case "createdTime":
    case "updatedTime": {
      const iso =
        cell.type === "timestamp"
          ? cell.value
          : column.columnType.type === "createdTime"
            ? row.createdAt
            : row.updatedAt
      return (
        <span className="ll-num font-mono text-xs text-ink-muted" title={iso}>
          {formatIsoTimestamp(iso)}
        </span>
      )
    }
    case "image":
      return (
        <ImageCell
          workspaceId={workspaceId}
          value={cell.type === "image" ? cell.value : null}
          variant={variant}
          onCommit={(next) =>
            onChange(next ? { type: "image", value: next } : { type: "empty" })
          }
        />
      )
  }
}

// -----------------------------------------------------------------------------
// 1. Title Cell (Editable + Expand Peek Drawer + Linked Doc button)
// -----------------------------------------------------------------------------

function TitleCell({
  row,
  value,
  variant,
  onCommit,
  onOpenRowDetail,
  onOpenRowDoc,
}: {
  row: DbRow
  value: string
  variant: "table" | "drawer"
  onCommit: (next: string) => Promise<void>
  onOpenRowDetail?: () => void
  onOpenRowDoc?: () => void
}) {
  const [draft, setDraft] = React.useState(value)
  const composingRef = React.useRef(false)
  const focusedRef = React.useRef(false)

  React.useEffect(() => {
    if (!focusedRef.current && !composingRef.current) {
      setDraft(value)
    }
  }, [value])

  const commit = () => {
    if (draft !== value) {
      void onCommit(draft)
    }
  }

  return (
    <div className="group/title flex min-w-0 items-center gap-1.5">
      <input
        type="text"
        value={draft}
        placeholder="Untitled"
        aria-label="Row title"
        data-testid={variant === "drawer" ? "db-drawer-title-input" : `db-cell-title-${row.id}`}
        onFocus={() => {
          focusedRef.current = true
        }}
        onCompositionStart={() => {
          composingRef.current = true
        }}
        onCompositionEnd={(e) => {
          composingRef.current = false
          setDraft(e.currentTarget.value)
        }}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => {
          focusedRef.current = false
          commit()
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !composingRef.current) {
            e.currentTarget.blur()
          } else if (e.key === "Escape") {
            setDraft(value)
            e.currentTarget.blur()
          }
        }}
        className={cn(
          "min-w-0 flex-1 bg-transparent font-hand font-bold text-ink outline-none placeholder:text-pencil-text focus:rounded-sm focus:bg-slip/80 focus:px-1.5",
          variant === "drawer" ? "font-script text-2xl leading-tight" : "text-[15px]",
        )}
      />
      {variant === "table" && onOpenRowDetail ? (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation()
            onOpenRowDetail()
          }}
          title="Open row details"
          aria-label="Open row details"
          data-testid={`db-row-expand-${row.id}`}
          className="inline-flex shrink-0 items-center gap-1 rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 py-0.5 text-[11px] font-semibold text-ink-soft opacity-75 transition-opacity hover:border-ink hover:bg-hi-select hover:text-ink group-hover/title:opacity-100"
        >
          <Icon name="arrow-up-right" size={12} />
          <span className="hidden sm:inline">Open</span>
        </button>
      ) : null}
      {variant === "table" && row.docId && onOpenRowDoc ? (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation()
            onOpenRowDoc()
          }}
          title="Open linked page"
          aria-label="Open linked page"
          className="inline-flex shrink-0 items-center rounded-sm p-1 text-ink-you hover:bg-hi-select"
        >
          <Icon name="book-open" size={13} />
        </button>
      ) : null}
    </div>
  )
}

// -----------------------------------------------------------------------------
// 2. Text Cell
// -----------------------------------------------------------------------------

function TextCell({
  value,
  variant,
  onCommit,
}: {
  value: string
  variant: "table" | "drawer"
  onCommit: (next: string) => Promise<void>
}) {
  const [draft, setDraft] = React.useState(value)
  const composingRef = React.useRef(false)
  const focusedRef = React.useRef(false)

  React.useEffect(() => {
    if (!focusedRef.current && !composingRef.current) {
      setDraft(value)
    }
  }, [value])

  const commit = () => {
    if (draft !== value) {
      void onCommit(draft)
    }
  }

  return (
    <input
      type="text"
      value={draft}
      placeholder={variant === "drawer" ? "Write a note..." : "—"}
      aria-label="Text cell"
      onFocus={() => {
        focusedRef.current = true
      }}
      onCompositionStart={() => {
        composingRef.current = true
      }}
      onCompositionEnd={(e) => {
        composingRef.current = false
        setDraft(e.currentTarget.value)
      }}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        focusedRef.current = false
        commit()
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" && !composingRef.current) {
          e.currentTarget.blur()
        } else if (e.key === "Escape") {
          setDraft(value)
          e.currentTarget.blur()
        }
      }}
      className={cn(
        "w-full min-w-0 bg-transparent font-hand text-ink outline-none placeholder:text-pencil-mark focus:rounded-sm focus:bg-slip/90 focus:px-1.5",
        variant === "drawer"
          ? "rounded-sm border border-(--ll-line-soft) bg-slip/60 px-2.5 py-1.5 text-sm focus:border-ink-you"
          : "text-sm",
      )}
    />
  )
}

// -----------------------------------------------------------------------------
// 3. Number Cell (Plain / Percent / Currency)
// -----------------------------------------------------------------------------

function NumberCell({
  value,
  format,
  variant,
  onCommit,
}: {
  value: number | null
  format: Extract<DbColumn["columnType"], { type: "number" }>["format"]
  variant: "table" | "drawer"
  onCommit: (num: number | null) => Promise<void>
}) {
  const [editing, setEditing] = React.useState(false)
  const [draft, setDraft] = React.useState(value === null ? "" : String(value))

  React.useEffect(() => {
    if (!editing) {
      setDraft(value === null ? "" : String(value))
    }
  }, [value, editing])

  const commit = () => {
    setEditing(false)
    const trimmed = draft.trim()
    if (!trimmed) {
      if (value !== null) void onCommit(null)
      return
    }
    const parsed = Number(trimmed)
    if (!Number.isNaN(parsed) && parsed !== value) {
      void onCommit(parsed)
    }
  }

  if (editing || variant === "drawer") {
    return (
      <div className="flex items-center gap-2">
        <input
          type="number"
          step="any"
          value={draft}
          autoFocus={variant === "table"}
          placeholder="0"
          aria-label="Number value"
          onFocus={() => setEditing(true)}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") e.currentTarget.blur()
            if (e.key === "Escape") {
              setDraft(value === null ? "" : String(value))
              setEditing(false)
            }
          }}
          className={cn(
            "ll-num w-full min-w-0 rounded-sm border border-(--ll-line) bg-slip px-2 py-1 font-mono text-sm text-ink outline-none focus:border-ink-you",
            variant === "table" && "h-7 text-end",
          )}
        />
        {variant === "drawer" && value !== null ? (
          <span className="ll-num shrink-0 font-mono text-xs text-ink-muted">
            {formatNumberValue(value, format)}
          </span>
        ) : null}
      </div>
    )
  }

  return (
    <button
      type="button"
      onClick={() => setEditing(true)}
      className="ll-num flex h-7 w-full items-center justify-end rounded-sm px-1.5 font-mono text-sm text-ink hover:bg-slip/80"
    >
      {value !== null ? (
        <span>{formatNumberValue(value, format)}</span>
      ) : (
        <span className="text-pencil-mark">—</span>
      )}
    </button>
  )
}

// -----------------------------------------------------------------------------
// 4. Select Cell (Single colored chip + create option inline)
// -----------------------------------------------------------------------------

function SelectCell({
  column,
  value,
  variant,
  onCommit,
  onAddOption,
}: {
  column: DbColumn
  value: string | null
  variant: "table" | "drawer"
  onCommit: (optionId: string | null) => Promise<void>
  onAddOption: (option: SelectOption) => Promise<DbColumn | null>
}) {
  const [open, setOpen] = React.useState(false)
  const [query, setQuery] = React.useState("")
  const [pickedColor, setPickedColor] = React.useState<string>(() =>
    pickNextOptionColor(getColumnOptions(column).length),
  )

  const options = getColumnOptions(column)
  const currentOption = value ? findOptionByIdOrLabel(column, value) : undefined
  const filtered = options.filter((o) =>
    o.label.toLowerCase().includes(query.trim().toLowerCase()),
  )
  const exactMatch = options.some(
    (o) => o.label.toLowerCase() === query.trim().toLowerCase(),
  )

  const handleCreate = async () => {
    const label = query.trim()
    if (!label) return
    const nextOption: SelectOption = {
      id: createLocalId("opt"),
      label,
      color: pickedColor,
    }
    await onAddOption(nextOption)
    await onCommit(nextOption.id)
    setQuery("")
    setPickedColor(pickNextOptionColor(options.length + 1))
    setOpen(false)
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(
            "flex min-h-7 w-full items-center gap-1.5 rounded-sm px-1 text-start transition-colors hover:bg-slip/80",
            variant === "drawer" && "min-h-8 border border-(--ll-line-soft) bg-slip/60 px-2",
          )}
        >
          {currentOption ? (
            <span
              className="inline-flex max-w-full items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-semibold"
              style={optionChipStyle(currentOption.color)}
            >
              <span
                className="size-2 shrink-0 rounded-full"
                style={{ backgroundColor: resolveOptionColor(currentOption.color) }}
              />
              <span className="truncate">{currentOption.label}</span>
            </span>
          ) : value ? (
            <span className="inline-flex items-center rounded-full border border-(--ll-line) bg-paper-shade px-2 py-0.5 text-xs font-semibold text-ink">
              {value}
            </span>
          ) : (
            <span className="text-xs text-pencil-mark">Select…</span>
          )}
        </button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-60 p-2.5">
        <div className="flex flex-col gap-2">
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && query.trim() && !exactMatch) {
                e.preventDefault()
                void handleCreate()
              }
            }}
            placeholder="Search or create option..."
            className="h-7 w-full rounded-sm border border-(--ll-line-soft) bg-paper px-2 font-hand text-xs text-ink outline-none focus:border-ink-you"
            autoFocus
          />

          <div className="flex max-h-44 flex-col gap-1 overflow-y-auto">
            {filtered.map((opt) => {
              const selected = currentOption?.id === opt.id
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => {
                    void onCommit(opt.id)
                    setOpen(false)
                  }}
                  className={cn(
                    "flex items-center justify-between gap-2 rounded-sm px-1.5 py-1 text-start hover:bg-hi-select",
                    selected && "bg-hi-select/70",
                  )}
                >
                  <span
                    className="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-semibold"
                    style={optionChipStyle(opt.color)}
                  >
                    <span
                      className="size-2 rounded-full"
                      style={{ backgroundColor: resolveOptionColor(opt.color) }}
                    />
                    <span>{opt.label}</span>
                  </span>
                  {selected ? <Icon name="check" size={14} className="text-ink-you" /> : null}
                </button>
              )
            })}
          </div>

          {query.trim() && !exactMatch ? (
            <div className="flex flex-col gap-1.5 border-t border-(--ll-line-soft) pt-2">
              <div className="flex items-center gap-1">
                {SELECT_COLOR_PALETTE.map((swatch) => (
                  <button
                    key={swatch.id}
                    type="button"
                    title={swatch.label}
                    onClick={() => setPickedColor(swatch.id)}
                    className={cn(
                      "size-4 rounded-full border transition-transform",
                      pickedColor === swatch.id ? "scale-115 border-ink ring-1 ring-ink" : "border-ink/20",
                    )}
                    style={{ backgroundColor: swatch.cssVar }}
                  />
                ))}
              </div>
              <Button
                type="button"
                size="xs"
                variant="outline"
                onClick={() => void handleCreate()}
                className="justify-start"
              >
                <Icon name="plus" size={12} />
                <span className="truncate">Create "{query.trim()}"</span>
              </Button>
            </div>
          ) : null}

          {value ? (
            <button
              type="button"
              onClick={() => {
                void onCommit(null)
                setOpen(false)
              }}
              className="flex items-center gap-1.5 border-t border-(--ll-line-soft) pt-1.5 text-xs text-ink-muted hover:text-destructive"
            >
              <Icon name="x" size={12} />
              <span>Clear selection</span>
            </button>
          ) : null}
        </div>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// 5. MultiSelect Cell
// -----------------------------------------------------------------------------

function MultiSelectCell({
  column,
  values,
  variant,
  onCommit,
  onAddOption,
}: {
  column: DbColumn
  values: string[]
  variant: "table" | "drawer"
  onCommit: (optionIds: string[]) => Promise<void>
  onAddOption: (option: SelectOption) => Promise<DbColumn | null>
}) {
  const [open, setOpen] = React.useState(false)
  const [query, setQuery] = React.useState("")
  const [pickedColor, setPickedColor] = React.useState<string>(() =>
    pickNextOptionColor(getColumnOptions(column).length),
  )

  const options = getColumnOptions(column)
  const filtered = options.filter((o) =>
    o.label.toLowerCase().includes(query.trim().toLowerCase()),
  )
  const exactMatch = options.some(
    (o) => o.label.toLowerCase() === query.trim().toLowerCase(),
  )

  const toggleOption = (id: string) => {
    const exists = values.includes(id)
    const next = exists ? values.filter((v) => v !== id) : [...values, id]
    void onCommit(next)
  }

  const handleCreate = async () => {
    const label = query.trim()
    if (!label) return
    const nextOption: SelectOption = {
      id: createLocalId("opt"),
      label,
      color: pickedColor,
    }
    await onAddOption(nextOption)
    await onCommit([...values, nextOption.id])
    setQuery("")
    setPickedColor(pickNextOptionColor(options.length + 1))
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <div
          role="button"
          tabIndex={0}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault()
              setOpen(true)
            }
          }}
          className={cn(
            "flex min-h-7 w-full cursor-pointer flex-wrap items-center gap-1 rounded-sm px-1 py-0.5 transition-colors hover:bg-slip/80",
            variant === "drawer" && "min-h-8 border border-(--ll-line-soft) bg-slip/60 px-2 py-1",
          )}
        >
          {values.length > 0 ? (
            values.map((id) => {
              const opt = findOptionByIdOrLabel(column, id)
              return (
                <span
                  key={id}
                  className="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-xs font-semibold"
                  style={optionChipStyle(opt?.color)}
                >
                  <span className="max-w-28 truncate">{opt?.label ?? id}</span>
                  <button
                    type="button"
                    aria-label={`Remove ${opt?.label ?? id}`}
                    onClick={(e) => {
                      e.stopPropagation()
                      void onCommit(values.filter((v) => v !== id))
                    }}
                    className="rounded-full opacity-70 hover:opacity-100"
                  >
                    <Icon name="x" size={10} />
                  </button>
                </span>
              )
            })
          ) : (
            <span className="text-xs text-pencil-mark">Add tags…</span>
          )}
        </div>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-64 p-2.5">
        <div className="flex flex-col gap-2">
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && query.trim() && !exactMatch) {
                e.preventDefault()
                void handleCreate()
              }
            }}
            placeholder="Search or create tag..."
            className="h-7 w-full rounded-sm border border-(--ll-line-soft) bg-paper px-2 font-hand text-xs text-ink outline-none focus:border-ink-you"
            autoFocus
          />

          <div className="flex max-h-44 flex-col gap-1 overflow-y-auto">
            {filtered.map((opt) => {
              const active = values.includes(opt.id)
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => toggleOption(opt.id)}
                  className={cn(
                    "flex items-center justify-between gap-2 rounded-sm px-1.5 py-1 text-start hover:bg-hi-select",
                    active && "bg-hi-select/60",
                  )}
                >
                  <span
                    className="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-semibold"
                    style={optionChipStyle(opt.color)}
                  >
                    <span
                      className="size-2 rounded-full"
                      style={{ backgroundColor: resolveOptionColor(opt.color) }}
                    />
                    <span>{opt.label}</span>
                  </span>
                  {active ? <Icon name="check" size={14} className="text-ink-you" /> : null}
                </button>
              )
            })}
          </div>

          {query.trim() && !exactMatch ? (
            <div className="flex flex-col gap-1.5 border-t border-(--ll-line-soft) pt-2">
              <div className="flex items-center gap-1">
                {SELECT_COLOR_PALETTE.map((swatch) => (
                  <button
                    key={swatch.id}
                    type="button"
                    title={swatch.label}
                    onClick={() => setPickedColor(swatch.id)}
                    className={cn(
                      "size-4 rounded-full border transition-transform",
                      pickedColor === swatch.id ? "scale-115 border-ink ring-1 ring-ink" : "border-ink/20",
                    )}
                    style={{ backgroundColor: swatch.cssVar }}
                  />
                ))}
              </div>
              <Button
                type="button"
                size="xs"
                variant="outline"
                onClick={() => void handleCreate()}
                className="justify-start"
              >
                <Icon name="plus" size={12} />
                <span className="truncate">Create "{query.trim()}"</span>
              </Button>
            </div>
          ) : null}
        </div>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// 6. Date Cell (Date + Optional End Date + Include Time)
// -----------------------------------------------------------------------------

function DateCell({
  value,
  variant,
  onCommit,
}: {
  value: { start: string; end: string | null; includeTime: boolean } | null
  variant: "table" | "drawer"
  onCommit: (next: { start: string; end: string | null; includeTime: boolean } | null) => Promise<void>
}) {
  const [open, setOpen] = React.useState(false)
  const start = value?.start ?? ""
  const end = value?.end ?? ""
  const includeTime = value?.includeTime ?? false

  const [draftStart, setDraftStart] = React.useState(start)
  const [draftEnd, setDraftEnd] = React.useState(end)
  const [draftIncludeTime, setDraftIncludeTime] = React.useState(includeTime)
  const [hasEnd, setHasEnd] = React.useState(Boolean(end))

  React.useEffect(() => {
    setDraftStart(value?.start ?? "")
    setDraftEnd(value?.end ?? "")
    setDraftIncludeTime(value?.includeTime ?? false)
    setHasEnd(Boolean(value?.end))
  }, [value, open])

  const apply = async (
    nextStart: string,
    nextEnd: string | null,
    nextIncludeTime: boolean,
  ) => {
    if (!nextStart.trim()) {
      await onCommit(null)
      return
    }
    await onCommit({
      start: nextStart,
      end: nextEnd && nextEnd.trim() ? nextEnd : null,
      includeTime: nextIncludeTime,
    })
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(
            "flex min-h-7 w-full items-center gap-1.5 rounded-sm px-1.5 text-start text-xs hover:bg-slip/80",
            variant === "drawer" && "min-h-8 border border-(--ll-line-soft) bg-slip/60 px-2.5 text-sm",
          )}
        >
          {value?.start ? (
            <>
              <Icon name="calendar" size={13} className="shrink-0 text-ink-you" />
              <span className="ll-num truncate font-mono text-xs text-ink">
                {formatIsoDateShort(value.start, value.includeTime)}
                {value.end ? ` → ${formatIsoDateShort(value.end, value.includeTime)}` : ""}
              </span>
            </>
          ) : (
            <span className="text-xs text-pencil-mark">Set date…</span>
          )}
        </button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-64 p-3">
        <div className="flex flex-col gap-2.5">
          <div className="flex items-center justify-between">
            <span className="font-script text-base font-bold text-ink">Date</span>
            <button
              type="button"
              onClick={() => {
                const today = toIsoDateKey(new Date())
                setDraftStart(today)
                void apply(today, hasEnd ? draftEnd : null, false)
                setOpen(false)
              }}
              className="text-xs font-semibold text-ink-you hover:underline"
            >
              Today
            </button>
          </div>

          <label className="flex flex-col gap-1 text-xs text-ink-muted">
            <span>Start</span>
            <input
              type={draftIncludeTime ? "datetime-local" : "date"}
              value={draftIncludeTime ? draftStart.slice(0, 16) : draftStart.slice(0, 10)}
              onChange={(e) => {
                const v = e.target.value
                setDraftStart(v)
                void apply(v, hasEnd ? draftEnd : null, draftIncludeTime)
              }}
              className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-mono text-xs text-ink"
            />
          </label>

          {hasEnd ? (
            <label className="flex flex-col gap-1 text-xs text-ink-muted">
              <span>End</span>
              <input
                type={draftIncludeTime ? "datetime-local" : "date"}
                value={draftIncludeTime ? draftEnd.slice(0, 16) : draftEnd.slice(0, 10)}
                onChange={(e) => {
                  const v = e.target.value
                  setDraftEnd(v)
                  void apply(draftStart, v, draftIncludeTime)
                }}
                className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-mono text-xs text-ink"
              />
            </label>
          ) : null}

          <div className="flex items-center justify-between gap-2 text-xs">
            <label className="flex cursor-pointer items-center gap-1.5 text-ink-soft">
              <input
                type="checkbox"
                checked={hasEnd}
                onChange={(e) => {
                  const next = e.target.checked
                  setHasEnd(next)
                  if (!next) {
                    setDraftEnd("")
                    void apply(draftStart, null, draftIncludeTime)
                  }
                }}
              />
              <span>End date</span>
            </label>
            <label className="flex cursor-pointer items-center gap-1.5 text-ink-soft">
              <input
                type="checkbox"
                checked={draftIncludeTime}
                onChange={(e) => {
                  const next = e.target.checked
                  setDraftIncludeTime(next)
                  const normalizedStart =
                    next && draftStart.length === 10
                      ? `${draftStart}T09:00`
                      : !next
                        ? draftStart.slice(0, 10)
                        : draftStart
                  setDraftStart(normalizedStart)
                  void apply(normalizedStart, hasEnd ? draftEnd : null, next)
                }}
              />
              <span>Time</span>
            </label>
          </div>

          {value ? (
            <button
              type="button"
              onClick={() => {
                void onCommit(null)
                setOpen(false)
              }}
              className="flex items-center gap-1.5 border-t border-(--ll-line-soft) pt-1.5 text-xs text-ink-muted hover:text-destructive"
            >
              <Icon name="x" size={12} />
              <span>Clear date</span>
            </button>
          ) : null}
        </div>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// 7. Progress Cell (Interactive 0-100% Looseleaf Progress + Slider)
// -----------------------------------------------------------------------------

function ProgressCell({
  value,
  variant,
  onCommit,
}: {
  value: number
  variant: "table" | "drawer"
  onCommit: (pct: number) => Promise<void>
}) {
  const [local, setLocal] = React.useState(value)
  const [open, setOpen] = React.useState(false)

  React.useEffect(() => {
    setLocal(value)
  }, [value])

  const progressTone = local >= 100 ? "green" : local >= 50 ? "blue" : "marker"
  const sliderTone = local >= 50 ? "blue" : "marker"

  if (variant === "drawer") {
    return (
      <div className="flex flex-col gap-2">
        <div className="flex items-center gap-3">
          <Slider
            value={[local]}
            min={0}
            max={100}
            step={5}
            tone={sliderTone}
            aria-label="Progress percentage"
            onValueChange={([v]) => setLocal(v)}
            onValueCommit={([v]) => void onCommit(v)}
            className="flex-1"
          />
          <span className="ll-num w-11 text-end font-mono text-xs font-bold text-ink">
            {local}%
          </span>
        </div>
        <div className="flex items-center gap-1">
          {[0, 25, 50, 75, 100].map((preset) => (
            <button
              key={preset}
              type="button"
              onClick={() => {
                setLocal(preset)
                void onCommit(preset)
              }}
              className={cn(
                "rounded-sm border px-1.5 py-0.5 font-mono text-[11px]",
                local === preset
                  ? "border-ink bg-hi-select font-bold text-ink"
                  : "border-(--ll-line-soft) bg-paper text-ink-soft hover:bg-paper-shade",
              )}
            >
              {preset}%
            </button>
          ))}
        </div>
      </div>
    )
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className="flex h-7 w-full items-center gap-2 rounded-sm px-1 hover:bg-slip/80"
          aria-label={`Progress ${local}%`}
        >
          <Progress value={local} size="sm" tone={progressTone} className="min-w-14 flex-1" />
          <span className="ll-num w-9 shrink-0 text-end font-mono text-xs text-ink-soft">
            {local}%
          </span>
        </button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-60 p-3">
        <div className="flex flex-col gap-2.5">
          <div className="flex items-center justify-between">
            <span className="font-script text-base font-bold text-ink">Progress</span>
            <span className="ll-num font-mono text-xs font-bold text-ink">{local}%</span>
          </div>
          <Slider
            value={[local]}
            min={0}
            max={100}
            step={5}
            tone={sliderTone}
            aria-label="Progress slider"
            onValueChange={([v]) => setLocal(v)}
            onValueCommit={([v]) => void onCommit(v)}
          />
          <div className="flex items-center justify-between gap-1">
            {[0, 25, 50, 75, 100].map((preset) => (
              <button
                key={preset}
                type="button"
                onClick={() => {
                  setLocal(preset)
                  void onCommit(preset)
                  setOpen(false)
                }}
                className={cn(
                  "flex-1 rounded-sm border py-0.5 font-mono text-[11px]",
                  local === preset
                    ? "border-ink bg-hi-select font-bold text-ink"
                    : "border-(--ll-line-soft) bg-paper text-ink-soft hover:bg-paper-shade",
                )}
              >
                {preset}%
              </button>
            ))}
          </div>
        </div>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// 8. Link Cell (Editable URL + Clickable External Preview)
// -----------------------------------------------------------------------------

function LinkCell({
  value,
  variant,
  onCommit,
}: {
  value: { url: string; title: string | null } | null
  variant: "table" | "drawer"
  onCommit: (next: { url: string; title: string | null } | null) => Promise<void>
}) {
  const [open, setOpen] = React.useState(false)
  const [urlDraft, setUrlDraft] = React.useState(value?.url ?? "")
  const [titleDraft, setTitleDraft] = React.useState(value?.title ?? "")

  React.useEffect(() => {
    setUrlDraft(value?.url ?? "")
    setTitleDraft(value?.title ?? "")
  }, [value, open])

  const safeHref = value?.url ? sanitizeExternalUrl(value.url) : null

  const save = async (e: React.FormEvent) => {
    e.preventDefault()
    const trimmedUrl = urlDraft.trim()
    if (!trimmedUrl) {
      await onCommit(null)
    } else {
      await onCommit({
        url: trimmedUrl,
        title: titleDraft.trim() ? titleDraft.trim() : null,
      })
    }
    setOpen(false)
  }

  return (
    <div
      className={cn(
        "flex min-w-0 items-center justify-between gap-1",
        variant === "drawer" && "rounded-sm border border-(--ll-line-soft) bg-slip/60 px-2 py-1",
      )}
    >
      {safeHref ? (
        <a
          href={safeHref}
          target="_blank"
          rel="noopener noreferrer"
          onClick={(e) => e.stopPropagation()}
          className="inline-flex min-w-0 flex-1 items-center gap-1 text-xs font-semibold text-link underline decoration-(--ll-line) underline-offset-2 hover:text-link-hover"
        >
          <span className="truncate">{value?.title || value?.url}</span>
          <Icon name="external-link" size={11} className="shrink-0" />
        </a>
      ) : (
        <span className="text-xs text-pencil-mark">No link</span>
      )}

      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <button
            type="button"
            aria-label="Edit link"
            className="shrink-0 rounded-sm p-1 text-ink-muted hover:bg-hi-select hover:text-ink"
          >
            <Icon name="pencil" size={12} />
          </button>
        </PopoverTrigger>
        <PopoverContent align="start" className="w-64 p-3">
          <form onSubmit={save} className="flex flex-col gap-2">
            <span className="font-script text-base font-bold text-ink">Edit Link</span>
            <input
              value={urlDraft}
              onChange={(e) => setUrlDraft(e.target.value)}
              placeholder="https://example.com"
              className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-mono text-xs text-ink outline-none focus:border-ink-you"
              autoFocus
            />
            <input
              value={titleDraft}
              onChange={(e) => setTitleDraft(e.target.value)}
              placeholder="Optional display label"
              className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-hand text-xs text-ink outline-none focus:border-ink-you"
            />
            <div className="flex items-center justify-between pt-1">
              {value ? (
                <button
                  type="button"
                  onClick={() => {
                    void onCommit(null)
                    setOpen(false)
                  }}
                  className="text-xs text-destructive hover:underline"
                >
                  Clear
                </button>
              ) : (
                <span />
              )}
              <Button type="submit" size="xs">
                Save
              </Button>
            </div>
          </form>
        </PopoverContent>
      </Popover>
    </div>
  )
}

// -----------------------------------------------------------------------------
// 9. Image Cell (Local Blob Upload + Thumbnail Preview)
// -----------------------------------------------------------------------------

function ImageCell({
  workspaceId,
  value,
  variant,
  onCommit,
}: {
  workspaceId: WorkspaceId
  value: { blobHash: string; alt: string } | null
  variant: "table" | "drawer"
  onCommit: (next: { blobHash: string; alt: string } | null) => Promise<void>
}) {
  const [open, setOpen] = React.useState(false)
  const [uploading, setUploading] = React.useState(false)
  const [altDraft, setAltDraft] = React.useState(value?.alt ?? "")
  const inputRef = React.useRef<HTMLInputElement | null>(null)

  React.useEffect(() => {
    setAltDraft(value?.alt ?? "")
  }, [value, open])

  const handleFile = async (file: File) => {
    setUploading(true)
    try {
      const meta = await uploadBlob(workspaceId, file)
      await onCommit({ blobHash: meta.hash, alt: altDraft.trim() || file.name })
      toast.success(`Uploaded ${file.name}`)
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to upload image")
    } finally {
      setUploading(false)
    }
  }

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(
            "flex items-center gap-2 rounded-sm px-1 py-0.5 text-start hover:bg-slip/80",
            variant === "drawer" ? "w-full border border-(--ll-line-soft) bg-slip/60 p-2" : "w-full",
          )}
        >
          {value?.blobHash ? (
            <>
              <BlobImage
                workspaceId={workspaceId}
                blobHash={value.blobHash}
                alt={value.alt}
                className={cn(
                  "shrink-0 rounded-sm border border-(--ll-line-soft)",
                  variant === "drawer" ? "h-14 w-20" : "h-7 w-10",
                )}
              />
              <span className="truncate text-xs text-ink-soft">
                {value.alt || "Image attached"}
              </span>
            </>
          ) : (
            <span className="inline-flex items-center gap-1.5 text-xs text-pencil-mark">
              <Icon name="image" size={13} />
              <span>Upload image…</span>
            </span>
          )}
        </button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-64 p-3">
        <div className="flex flex-col gap-2.5">
          <span className="font-script text-base font-bold text-ink">Image Attachment</span>
          {value?.blobHash ? (
            <BlobImage
              workspaceId={workspaceId}
              blobHash={value.blobHash}
              alt={value.alt}
              className="max-h-36 w-full rounded-sm border border-(--ll-line-soft)"
            />
          ) : null}

          <input
            ref={inputRef}
            type="file"
            accept="image/*"
            className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0]
              if (file) void handleFile(file)
              e.target.value = ""
            }}
          />

          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={uploading}
            onClick={() => inputRef.current?.click()}
          >
            <Icon name={uploading ? "loader-circle" : "upload"} size={14} className={uploading ? "animate-spin" : undefined} />
            <span>{uploading ? "Uploading…" : value?.blobHash ? "Replace image" : "Choose image"}</span>
          </Button>

          {value?.blobHash ? (
            <>
              <input
                value={altDraft}
                onChange={(e) => setAltDraft(e.target.value)}
                onBlur={() => {
                  if (altDraft !== value.alt) {
                    void onCommit({ blobHash: value.blobHash, alt: altDraft })
                  }
                }}
                placeholder="Alt text / caption"
                className="h-7 rounded-sm border border-(--ll-line-soft) bg-paper px-2 font-hand text-xs text-ink outline-none focus:border-ink-you"
              />
              <button
                type="button"
                onClick={() => {
                  void onCommit(null)
                  setOpen(false)
                }}
                className="flex items-center gap-1.5 text-xs text-destructive hover:underline"
              >
                <Icon name="trash" size={12} />
                <span>Remove image</span>
              </button>
            </>
          ) : null}
        </div>
      </PopoverContent>
    </Popover>
  )
}
