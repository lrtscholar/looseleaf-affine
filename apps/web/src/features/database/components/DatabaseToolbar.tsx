import * as React from "react"
import { toast } from "sonner"

import type {
  DbColumn,
  DbFilter,
  DbSort,
  DbView,
  FilterMethod,
  FilterValue,
  SortDirection,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Icon } from "@/components/ui/icon"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Separator } from "@/components/ui/separator"
import { cn } from "@/lib/utils"
import type { DatabaseActions } from "../types"
import {
  COLUMN_TYPE_MAP,
  VIEW_KIND_LIST,
  VIEW_KIND_MAP,
  createDefaultFilterForColumn,
  exportDatabaseToCsv,
  formatFilterChipLabel,
  getColumnOptions,
  getFilterOperatorMeta,
  getFilterOperatorsForColumn,
  optionChipStyle,
  toIsoDateKey,
} from "../utils"
import { AddColumnPopover } from "./ColumnConfigPopover"

export interface DatabaseToolbarProps {
  actions: DatabaseActions
  compact?: boolean
  onConvertToBlocks?: () => Promise<void>
  onConvertToGroup?: () => Promise<void>
}

export function DatabaseToolbar({
  actions,
  compact = false,
  onConvertToBlocks,
  onConvertToGroup,
}: DatabaseToolbarProps) {
  const { database, activeView, searchText, setSearchText } = actions
  const [titleDraft, setTitleDraft] = React.useState(database.title)
  const [renamingViewId, setRenamingViewId] = React.useState<string | null>(null)
  const [viewNameDraft, setViewNameDraft] = React.useState("")
  const [converting, setConverting] = React.useState<"blocks" | "group" | null>(null)

  React.useEffect(() => {
    setTitleDraft(database.title)
  }, [database.title])

  const commitTitle = () => {
    const trimmed = titleDraft.trim() || "Untitled Database"
    if (trimmed !== database.title) {
      void actions.updateTitle(trimmed)
    } else {
      setTitleDraft(database.title)
    }
  }

  const startRenameView = (view: DbView) => {
    setRenamingViewId(view.id)
    setViewNameDraft(view.name)
  }

  const commitRenameView = async (view: DbView) => {
    const trimmed = viewNameDraft.trim()
    setRenamingViewId(null)
    if (trimmed && trimmed !== view.name) {
      await actions.updateView({ ...view, name: trimmed })
    }
  }

  const seenKinds = new Set<string>()
  const activeFilters = activeView.filters
  const activeSorts = activeView.sorts
  const hasActivePills = activeFilters.length > 0 || activeSorts.length > 0 || searchText.trim().length > 0

  const handleExportCsv = () => {
    const flatRows = actions.groups.flatMap((g) => g.rows)
    const uniqueRows = Array.from(new Map(flatRows.map((r) => [r.id, r])).values())
    const csv = exportDatabaseToCsv(database, uniqueRows)
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8" })
    const url = URL.createObjectURL(blob)
    const a = document.createElement("a")
    a.href = url
    a.download = `${(database.title || "database").replace(/[^a-z0-9-_]+/gi, "_")}.csv`
    a.click()
    URL.revokeObjectURL(url)
    toast.success("Exported CSV")
  }

  return (
    <div className="flex flex-col gap-2.5 border-b border-(--ll-line-soft) pb-3">
      {/* Row 1: Full Untruncated Database Title + Row Count + Primary + New Record */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-[220px] flex-1 items-center gap-2">
          <Icon name="table" size={18} className="shrink-0 text-ink-you" />
          <input
            type="text"
            value={titleDraft}
            onChange={(e) => setTitleDraft(e.target.value)}
            onBlur={commitTitle}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur()
              if (e.key === "Escape") {
                setTitleDraft(database.title)
                e.currentTarget.blur()
              }
            }}
            aria-label="Database title"
            data-testid="db-title-input"
            placeholder="Untitled Database"
            className="min-w-0 flex-1 bg-transparent font-script text-2xl leading-none font-bold text-ink outline-none placeholder:text-pencil-text focus:rounded-sm focus:bg-slip/80 focus:px-1.5"
          />
          <Badge variant="outline" size="sm" className="ll-num shrink-0 font-mono">
            {actions.totalRows} {actions.totalRows === 1 ? "row" : "rows"}
          </Badge>
        </div>

        {/* Primary + New Record Button */}
        <Button
          type="button"
          size="sm"
          data-testid="db-add-row"
          onClick={() => void actions.addRow()}
          className="shrink-0"
        >
          <Icon name="plus" size={14} />
          <span>{compact ? "New" : "New Record"}</span>
        </Button>
      </div>

      {/* Row 2: View Switcher Tabs + Search + Filter/Sort/Group/Properties/More */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-1">
          {database.views.map((view) => {
            const isActive = view.id === activeView.id
            const meta = VIEW_KIND_MAP[view.kind]
            const isFirstOfKind = !seenKinds.has(view.kind)
            seenKinds.add(view.kind)
            const testId = isFirstOfKind ? `db-view-tab-${view.kind}` : `db-view-tab-${view.id}`

            if (renamingViewId === view.id) {
              return (
                <div
                  key={view.id}
                  className="flex items-center gap-1 rounded-sm border border-ink-you bg-slip px-2 py-0.5"
                >
                  <Icon name={meta.icon} size={13} className="text-ink-you" />
                  <input
                    value={viewNameDraft}
                    onChange={(e) => setViewNameDraft(e.target.value)}
                    onBlur={() => void commitRenameView(view)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void commitRenameView(view)
                      if (e.key === "Escape") setRenamingViewId(null)
                    }}
                    autoFocus
                    aria-label="Rename view"
                    className="h-6 w-24 bg-transparent font-hand text-xs font-bold text-ink outline-none"
                  />
                </div>
              )
            }

            return (
              <div
                key={view.id}
                className={cn(
                  "group/tab inline-flex items-center rounded-sm border transition-colors",
                  isActive
                    ? "border-ink bg-hi-select text-ink shadow-xs"
                    : "border-transparent bg-transparent text-ink-soft hover:border-(--ll-line-soft) hover:bg-paper-shade/60 hover:text-ink",
                )}
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={isActive}
                  data-testid={testId}
                  data-view-id={view.id}
                  data-view-kind={view.kind}
                  onClick={() => void actions.selectView(view.id)}
                  onDoubleClick={() => startRenameView(view)}
                  className="inline-flex h-7 items-center gap-1.5 px-2.5 font-hand text-xs font-bold"
                >
                  <Icon name={meta.icon} size={13} className={isActive ? "text-ink" : "text-ink-muted"} />
                  <span>{view.name}</span>
                </button>

                {isActive ? (
                  <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                      <button
                        type="button"
                        aria-label={`Manage ${view.name} view`}
                        data-testid={`db-view-menu-${view.kind}`}
                        className="me-1 rounded-sm p-0.5 text-ink-soft hover:bg-paper/60 hover:text-ink"
                      >
                        <Icon name="chevron-down" size={12} />
                      </button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="start" className="w-44">
                      <DropdownMenuItem onSelect={() => startRenameView(view)}>
                        <Icon name="pencil" size={13} />
                        <span>Rename view</span>
                      </DropdownMenuItem>
                      <DropdownMenuItem
                        onSelect={() => void actions.addView(view.kind, `${view.name} Copy`)}
                      >
                        <Icon name="copy" size={13} />
                        <span>Duplicate view</span>
                      </DropdownMenuItem>
                      <DropdownMenuSeparator />
                      <DropdownMenuItem
                        variant="destructive"
                        disabled={database.views.length <= 1}
                        onSelect={() => void actions.deleteView(view.id)}
                      >
                        <Icon name="trash" size={13} />
                        <span>Delete view</span>
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                ) : null}
              </div>
            )
          })}

          {/* + Add View Dropdown */}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                data-testid="db-add-view-btn"
                className="inline-flex h-7 items-center gap-1 rounded-sm border border-dashed border-(--ll-line) px-2 font-hand text-xs font-semibold text-ink-soft transition-colors hover:border-ink hover:bg-slip hover:text-ink"
              >
                <Icon name="plus" size={12} />
                <span>Add View</span>
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-44">
              <DropdownMenuLabel>Create View</DropdownMenuLabel>
              {VIEW_KIND_LIST.map((item) => (
                <DropdownMenuItem
                  key={item.kind}
                  data-testid={`db-add-view-${item.kind}`}
                  onSelect={() => void actions.addView(item.kind)}
                >
                  <Icon name={item.icon} size={14} />
                  <span>{item.label}</span>
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        </div>

        {/* Search + View Controls */}
        <div className="flex flex-wrap items-center gap-1.5">
          {/* Inline Search */}
          <div className="relative flex items-center">
            <Icon
              name="search"
              size={13}
              className="pointer-events-none absolute start-2 text-ink-muted"
            />
            <input
              type="text"
              value={searchText}
              onChange={(e) => setSearchText(e.target.value)}
              placeholder="Search records..."
              aria-label="Search database"
              data-testid="db-search-input"
              className={cn(
                "h-7 rounded-sm border border-(--ll-line-soft) bg-slip/80 ps-7 pe-6 font-hand text-xs text-ink outline-none transition-all placeholder:text-pencil-text focus:border-ink-you focus:bg-slip",
                compact ? "w-36 focus:w-44" : "w-44 focus:w-52",
              )}
            />
            {searchText ? (
              <button
                type="button"
                aria-label="Clear search"
                onClick={() => setSearchText("")}
                className="absolute end-1.5 rounded-full p-0.5 text-ink-muted hover:text-ink"
              >
                <Icon name="x" size={11} />
              </button>
            ) : null}
          </div>

          {/* Filter Popover */}
          <FilterPopover actions={actions} compact={compact} />

          {/* Sort Popover */}
          <SortPopover actions={actions} compact={compact} />

          {/* Group By Popover */}
          <GroupByPopover actions={actions} compact={compact} />

          {/* Properties Visibility & Reorder Popover */}
          <PropertiesPopover actions={actions} compact={compact} />

          {/* More (...) Menu */}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                aria-label="Database actions"
                data-testid="db-more-menu-btn"
              >
                <Icon name="ellipsis" size={15} />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <DropdownMenuLabel>Database Actions</DropdownMenuLabel>
              <DropdownMenuItem
                data-testid="db-convert-to-blocks"
                disabled={converting !== null}
                onSelect={() => {
                  if (!onConvertToBlocks) {
                    toast.info("Convert to Page Blocks is available inside a Page document.")
                    return
                  }
                  setConverting("blocks")
                  void onConvertToBlocks()
                    .catch((err) =>
                      toast.error(err instanceof Error ? err.message : "Conversion failed"),
                    )
                    .finally(() => setConverting(null))
                }}
              >
                <Icon name="file-text" size={14} />
                <span>Convert to Page Blocks</span>
              </DropdownMenuItem>
              <DropdownMenuItem
                data-testid="db-convert-to-group"
                disabled={converting !== null}
                onSelect={() => {
                  if (!onConvertToGroup) {
                    toast.info("Convert to Edgeless Group is available on an Edgeless canvas.")
                    return
                  }
                  setConverting("group")
                  void onConvertToGroup()
                    .catch((err) =>
                      toast.error(err instanceof Error ? err.message : "Conversion failed"),
                    )
                    .finally(() => setConverting(null))
                }}
              >
                <Icon name="frame" size={14} />
                <span>Convert to Edgeless Group</span>
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={handleExportCsv}>
                <Icon name="download" size={14} />
                <span>Export CSV</span>
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>

      {/* Row 3: Active Removable Filter & Sort Chips */}
      {hasActivePills ? (
        <div
          className="flex flex-wrap items-center gap-1.5 pt-0.5"
          data-testid="db-active-chips-bar"
        >
          {searchText.trim() ? (
            <Badge
              variant="secondary"
              size="sm"
              className="gap-1.5 pe-1.5"
              data-testid="db-search-chip"
            >
              <Icon name="search" size={11} />
              <span>Search: "{searchText.trim()}"</span>
              <button
                type="button"
                aria-label="Clear search"
                onClick={() => setSearchText("")}
                className="rounded-full p-0.5 hover:bg-paper/70"
              >
                <Icon name="x" size={10} />
              </button>
            </Badge>
          ) : null}

          {activeFilters.map((filter, idx) => {
            const col = database.columns.find((c) => c.id === filter.columnId)
            return (
              <Badge
                key={`${filter.columnId}-${filter.method}-${idx}`}
                variant="outline"
                size="sm"
                className="gap-1.5 bg-slip pe-1.5"
                data-testid={`db-filter-chip-${idx}`}
              >
                <Icon name="list-filter" size={11} className="text-ink-you" />
                <span>{formatFilterChipLabel(filter, col)}</span>
                <button
                  type="button"
                  aria-label="Remove filter"
                  onClick={() => {
                    const next = activeFilters.filter((_, i) => i !== idx)
                    void actions.updateView({ ...activeView, filters: next })
                  }}
                  className="rounded-full p-0.5 hover:bg-paper-shade"
                >
                  <Icon name="x" size={10} />
                </button>
              </Badge>
            )
          })}

          {activeSorts.map((sort, idx) => {
            const col = database.columns.find((c) => c.id === sort.columnId)
            return (
              <Badge
                key={`${sort.columnId}-${idx}`}
                variant="outline"
                size="sm"
                className="gap-1 bg-slip pe-1.5"
                data-testid={`db-sort-chip-${idx}`}
              >
                <button
                  type="button"
                  onClick={() => {
                    const next = activeSorts.map((s, i) =>
                      i === idx
                        ? { ...s, direction: (s.direction === "asc" ? "desc" : "asc") as SortDirection }
                        : s,
                    )
                    void actions.updateView({ ...activeView, sorts: next })
                  }}
                  className="inline-flex items-center gap-1"
                  title="Click to flip sort direction"
                >
                  <Icon name={sort.direction === "asc" ? "arrow-up" : "arrow-down"} size={11} className="text-ink-you" />
                  <span>{col?.name ?? "Column"}</span>
                </button>
                <button
                  type="button"
                  aria-label="Remove sort"
                  onClick={() => {
                    const next = activeSorts.filter((_, i) => i !== idx)
                    void actions.updateView({ ...activeView, sorts: next })
                  }}
                  className="rounded-full p-0.5 hover:bg-paper-shade"
                >
                  <Icon name="x" size={10} />
                </button>
              </Badge>
            )
          })}

          <button
            type="button"
            onClick={() => {
              setSearchText("")
              void actions.updateView({ ...activeView, filters: [], sorts: [] })
            }}
            className="ms-1 text-xs font-semibold text-ink-muted hover:text-destructive hover:underline"
          >
            Clear all
          </button>
        </div>
      ) : null}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Filter Popover
// -----------------------------------------------------------------------------

function FilterPopover({ actions, compact }: { actions: DatabaseActions; compact: boolean }) {
  const { database, activeView } = actions
  const count = activeView.filters.length

  const updateFilterAt = (index: number, nextFilter: DbFilter) => {
    const next = activeView.filters.map((f, i) => (i === index ? nextFilter : f))
    void actions.updateView({ ...activeView, filters: next })
  }

  const removeFilterAt = (index: number) => {
    const next = activeView.filters.filter((_, i) => i !== index)
    void actions.updateView({ ...activeView, filters: next })
  }

  const addFilter = () => {
    const defaultCol = database.columns[0]
    if (!defaultCol) return
    const next = [...activeView.filters, createDefaultFilterForColumn(defaultCol)]
    void actions.updateView({ ...activeView, filters: next })
  }

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant={count > 0 ? "secondary" : "ghost"}
          size="xs"
          data-testid="db-filter-btn"
          className="h-7 px-2"
        >
          <Icon name="list-filter" size={13} />
          {!compact ? <span>Filter</span> : null}
          {count > 0 ? (
            <span className="ll-num rounded-full bg-ink px-1.5 font-mono text-[10px] text-paper">
              {count}
            </span>
          ) : null}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-[420px] max-w-[94vw] p-3.5" data-testid="db-filter-popover">
        <div className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <span className="font-script text-lg leading-none font-bold text-ink">
              Filter Rules
            </span>
            {count > 0 ? (
              <button
                type="button"
                onClick={() => void actions.updateView({ ...activeView, filters: [] })}
                className="text-xs font-semibold text-destructive hover:underline"
              >
                Clear all
              </button>
            ) : null}
          </div>

          {count === 0 ? (
            <p className="text-xs text-ink-muted">
              No active filters. Add a rule to narrow rows across this view.
            </p>
          ) : (
            <div className="flex max-h-64 flex-col gap-2 overflow-y-auto pe-1">
              {activeView.filters.map((filter, idx) => (
                <FilterRuleRow
                  key={idx}
                  index={idx}
                  filter={filter}
                  columns={database.columns}
                  onChange={(f) => updateFilterAt(idx, f)}
                  onRemove={() => removeFilterAt(idx)}
                />
              ))}
            </div>
          )}

          <div className="flex items-center justify-between border-t border-(--ll-line-soft) pt-2">
            <Button
              type="button"
              size="xs"
              variant="outline"
              onClick={addFilter}
              data-testid="db-add-filter-rule"
            >
              <Icon name="plus" size={12} />
              <span>Add filter rule</span>
            </Button>
            <span className="font-mono text-[11px] text-ink-muted">Matches all rules</span>
          </div>
        </div>
      </PopoverContent>
    </Popover>
  )
}

function FilterRuleRow({
  index,
  filter,
  columns,
  onChange,
  onRemove,
}: {
  index: number
  filter: DbFilter
  columns: DbColumn[]
  onChange: (next: DbFilter) => void
  onRemove: () => void
}) {
  const col = columns.find((c) => c.id === filter.columnId) ?? columns[0]
  const ops = col ? getFilterOperatorsForColumn(col) : []
  const opMeta = getFilterOperatorMeta(col, filter.method)

  const handleColumnChange = (columnId: string) => {
    const nextCol = columns.find((c) => c.id === columnId)
    if (!nextCol) return
    onChange(createDefaultFilterForColumn(nextCol))
  }

  const handleMethodChange = (method: FilterMethod) => {
    const nextMeta = getFilterOperatorMeta(col, method)
    let nextValue: FilterValue | null = filter.value
    if (nextMeta.valueKind === "none") {
      nextValue = null
    } else if (nextMeta.valueKind === "bool") {
      nextValue = { type: "bool", value: true }
    } else if (nextMeta.valueKind === "number") {
      nextValue = {
        type: "number",
        value: filter.value?.type === "number" ? filter.value.value : 0,
      }
    } else if (nextMeta.valueKind === "select") {
      const firstOpt = col ? getColumnOptions(col)[0] : undefined
      nextValue = {
        type: "string",
        value:
          filter.value?.type === "string"
            ? filter.value.value
            : firstOpt?.id ?? "",
      }
    } else if (nextMeta.valueKind === "multiSelect") {
      const firstOpt = col ? getColumnOptions(col)[0] : undefined
      nextValue = {
        type: "strings",
        value:
          filter.value?.type === "strings"
            ? filter.value.value
            : firstOpt
              ? [firstOpt.id]
              : [],
      }
    } else if (nextMeta.valueKind === "date") {
      nextValue = {
        type: "date",
        value:
          filter.value?.type === "date"
            ? filter.value.value
            : toIsoDateKey(new Date()),
      }
    } else if (nextMeta.valueKind === "dateRange") {
      const today = toIsoDateKey(new Date())
      nextValue = {
        type: "dateRange",
        value:
          filter.value?.type === "dateRange"
            ? filter.value.value
            : { start: today, end: today },
      }
    } else {
      nextValue = {
        type: "string",
        value: filter.value?.type === "string" ? filter.value.value : "",
      }
    }
    onChange({ ...filter, method, value: nextValue })
  }

  return (
    <div
      className="flex flex-wrap items-center gap-1.5 rounded-sm border border-(--ll-line-soft) bg-paper/75 p-2"
      data-testid={`db-filter-rule-${index}`}
    >
      <select
        aria-label="Filter column"
        value={col?.id ?? ""}
        onChange={(e) => handleColumnChange(e.target.value)}
        className="h-7 max-w-28 rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 font-hand text-xs font-semibold text-ink"
      >
        {columns.map((c) => (
          <option key={c.id} value={c.id}>
            {c.name}
          </option>
        ))}
      </select>

      <select
        aria-label="Filter operator"
        value={filter.method}
        onChange={(e) => handleMethodChange(e.target.value as FilterMethod)}
        className="h-7 max-w-32 rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 font-hand text-xs text-ink"
      >
        {ops.map((o) => (
          <option key={o.method} value={o.method}>
            {o.label}
          </option>
        ))}
      </select>

      {/* Value input */}
      {opMeta.valueKind === "text" ? (
        <input
          type="text"
          value={filter.value?.type === "string" ? filter.value.value : ""}
          onChange={(e) =>
            onChange({ ...filter, value: { type: "string", value: e.target.value } })
          }
          placeholder="Value..."
          aria-label="Filter value"
          className="h-7 min-w-24 flex-1 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-hand text-xs text-ink outline-none focus:border-ink-you"
        />
      ) : null}

      {opMeta.valueKind === "number" ? (
        <input
          type="number"
          step="any"
          value={filter.value?.type === "number" ? filter.value.value : 0}
          onChange={(e) =>
            onChange({
              ...filter,
              value: { type: "number", value: Number(e.target.value) || 0 },
            })
          }
          aria-label="Filter number"
          className="ll-num h-7 w-24 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-mono text-xs text-ink outline-none focus:border-ink-you"
        />
      ) : null}

      {opMeta.valueKind === "bool" ? (
        <select
          aria-label="Filter boolean"
          value={filter.value?.type === "bool" && !filter.value.value ? "false" : "true"}
          onChange={(e) =>
            onChange({ ...filter, value: { type: "bool", value: e.target.value === "true" } })
          }
          className="h-7 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-hand text-xs text-ink"
        >
          <option value="true">Checked</option>
          <option value="false">Unchecked</option>
        </select>
      ) : null}

      {opMeta.valueKind === "select" && col ? (
        <select
          aria-label="Filter option"
          value={filter.value?.type === "string" ? filter.value.value : ""}
          onChange={(e) =>
            onChange({ ...filter, value: { type: "string", value: e.target.value } })
          }
          className="h-7 min-w-24 flex-1 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-hand text-xs text-ink"
        >
          <option value="">Choose option...</option>
          {getColumnOptions(col).map((o) => (
            <option key={o.id} value={o.id}>
              {o.label}
            </option>
          ))}
        </select>
      ) : null}

      {opMeta.valueKind === "multiSelect" && col ? (
        <div className="flex flex-1 flex-wrap gap-1">
          {getColumnOptions(col).map((opt) => {
            const current = filter.value?.type === "strings" ? filter.value.value : []
            const active = current.includes(opt.id)
            return (
              <button
                key={opt.id}
                type="button"
                onClick={() => {
                  const nextIds = active
                    ? current.filter((x) => x !== opt.id)
                    : [...current, opt.id]
                  onChange({ ...filter, value: { type: "strings", value: nextIds } })
                }}
                className={cn(
                  "rounded-full border px-1.5 py-0.5 text-[11px] font-semibold transition-opacity",
                  active ? "opacity-100 ring-1 ring-ink" : "opacity-50 hover:opacity-85",
                )}
                style={optionChipStyle(opt.color)}
              >
                {opt.label}
              </button>
            )
          })}
        </div>
      ) : null}

      {opMeta.valueKind === "date" ? (
        <input
          type="date"
          value={filter.value?.type === "date" ? filter.value.value : ""}
          onChange={(e) =>
            onChange({ ...filter, value: { type: "date", value: e.target.value } })
          }
          aria-label="Filter date"
          className="h-7 rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 font-mono text-xs text-ink"
        />
      ) : null}

      {opMeta.valueKind === "dateRange" ? (
        <div className="flex items-center gap-1">
          <input
            type="date"
            value={filter.value?.type === "dateRange" ? filter.value.value.start : ""}
            onChange={(e) => {
              const prevEnd =
                filter.value?.type === "dateRange" ? filter.value.value.end : e.target.value
              onChange({
                ...filter,
                value: { type: "dateRange", value: { start: e.target.value, end: prevEnd } },
              })
            }}
            aria-label="Filter start date"
            className="h-7 w-28 rounded-sm border border-(--ll-line-soft) bg-slip px-1 font-mono text-[11px] text-ink"
          />
          <span className="text-xs text-ink-muted">–</span>
          <input
            type="date"
            value={filter.value?.type === "dateRange" ? filter.value.value.end : ""}
            onChange={(e) => {
              const prevStart =
                filter.value?.type === "dateRange" ? filter.value.value.start : e.target.value
              onChange({
                ...filter,
                value: { type: "dateRange", value: { start: prevStart, end: e.target.value } },
              })
            }}
            aria-label="Filter end date"
            className="h-7 w-28 rounded-sm border border-(--ll-line-soft) bg-slip px-1 font-mono text-[11px] text-ink"
          />
        </div>
      ) : null}

      <button
        type="button"
        aria-label="Remove filter rule"
        onClick={onRemove}
        className="ms-auto rounded-sm p-1 text-ink-muted hover:bg-paper-shade hover:text-destructive"
      >
        <Icon name="x" size={13} />
      </button>
    </div>
  )
}

// -----------------------------------------------------------------------------
// Sort Popover (Multi-Key Asc / Desc)
// -----------------------------------------------------------------------------

function SortPopover({ actions, compact }: { actions: DatabaseActions; compact: boolean }) {
  const { database, activeView } = actions
  const count = activeView.sorts.length

  const updateSort = (idx: number, nextSort: DbSort) => {
    const next = activeView.sorts.map((s, i) => (i === idx ? nextSort : s))
    void actions.updateView({ ...activeView, sorts: next })
  }

  const moveSort = (idx: number, delta: -1 | 1) => {
    const target = idx + delta
    if (target < 0 || target >= activeView.sorts.length) return
    const next = [...activeView.sorts]
    const [item] = next.splice(idx, 1)
    next.splice(target, 0, item)
    void actions.updateView({ ...activeView, sorts: next })
  }

  const addSort = () => {
    const used = new Set(activeView.sorts.map((s) => s.columnId))
    const nextCol = database.columns.find((c) => !used.has(c.id)) ?? database.columns[0]
    if (!nextCol) return
    void actions.updateView({
      ...activeView,
      sorts: [...activeView.sorts, { columnId: nextCol.id, direction: "asc" }],
    })
  }

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant={count > 0 ? "secondary" : "ghost"}
          size="xs"
          data-testid="db-sort-btn"
          className="h-7 px-2"
        >
          <Icon name="arrow-up-down" size={13} />
          {!compact ? <span>Sort</span> : null}
          {count > 0 ? (
            <span className="ll-num rounded-full bg-ink px-1.5 font-mono text-[10px] text-paper">
              {count}
            </span>
          ) : null}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-80 p-3.5" data-testid="db-sort-popover">
        <div className="flex flex-col gap-3">
          <div className="flex items-center justify-between">
            <span className="font-script text-lg leading-none font-bold text-ink">
              Sort Order
            </span>
            {count > 0 ? (
              <button
                type="button"
                onClick={() => void actions.updateView({ ...activeView, sorts: [] })}
                className="text-xs font-semibold text-destructive hover:underline"
              >
                Clear all
              </button>
            ) : null}
          </div>

          {count === 0 ? (
            <p className="text-xs text-ink-muted">
              Rows follow manual order. Add one or more sort keys below.
            </p>
          ) : (
            <div className="flex flex-col gap-1.5">
              {activeView.sorts.map((sort, idx) => (
                <div
                  key={`${sort.columnId}-${idx}`}
                  className="flex items-center gap-1.5 rounded-sm border border-(--ll-line-soft) bg-paper/75 p-1.5"
                >
                  <div className="flex flex-col">
                    <button
                      type="button"
                      disabled={idx === 0}
                      onClick={() => moveSort(idx, -1)}
                      aria-label="Move sort up"
                      className="text-ink-muted hover:text-ink disabled:opacity-30"
                    >
                      <Icon name="chevron-up" size={11} />
                    </button>
                    <button
                      type="button"
                      disabled={idx === count - 1}
                      onClick={() => moveSort(idx, 1)}
                      aria-label="Move sort down"
                      className="text-ink-muted hover:text-ink disabled:opacity-30"
                    >
                      <Icon name="chevron-down" size={11} />
                    </button>
                  </div>

                  <select
                    aria-label="Sort column"
                    value={sort.columnId}
                    onChange={(e) => updateSort(idx, { ...sort, columnId: e.target.value })}
                    className="h-7 min-w-0 flex-1 rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 font-hand text-xs font-semibold text-ink"
                  >
                    {database.columns.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                  </select>

                  <select
                    aria-label="Sort direction"
                    value={sort.direction}
                    onChange={(e) =>
                      updateSort(idx, { ...sort, direction: e.target.value as SortDirection })
                    }
                    className="h-7 rounded-sm border border-(--ll-line-soft) bg-slip px-1.5 font-hand text-xs text-ink"
                  >
                    <option value="asc">Asc ↑</option>
                    <option value="desc">Desc ↓</option>
                  </select>

                  <button
                    type="button"
                    aria-label="Remove sort"
                    onClick={() =>
                      void actions.updateView({
                        ...activeView,
                        sorts: activeView.sorts.filter((_, i) => i !== idx),
                      })
                    }
                    className="rounded-sm p-1 text-ink-muted hover:bg-paper-shade hover:text-destructive"
                  >
                    <Icon name="x" size={12} />
                  </button>
                </div>
              ))}
            </div>
          )}

          <Button
            type="button"
            size="xs"
            variant="outline"
            onClick={addSort}
            data-testid="db-add-sort-rule"
            className="w-fit"
          >
            <Icon name="plus" size={12} />
            <span>Add sort</span>
          </Button>
        </div>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// Group By Popover (+ Calendar Date Column / Gallery Cover Column)
// -----------------------------------------------------------------------------

function GroupByPopover({ actions, compact }: { actions: DatabaseActions; compact: boolean }) {
  const { database, activeView } = actions
  const groupCol = activeView.groupBy
    ? database.columns.find((c) => c.id === activeView.groupBy?.columnId)
    : undefined
  const dateColumns = database.columns.filter(
    (c) =>
      c.columnType.type === "date" ||
      c.columnType.type === "createdTime" ||
      c.columnType.type === "updatedTime",
  )
  const imageColumns = database.columns.filter((c) => c.columnType.type === "image")

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant={groupCol ? "secondary" : "ghost"}
          size="xs"
          data-testid="db-groupby-btn"
          className="h-7 px-2"
        >
          <Icon name="sliders-horizontal" size={13} />
          {!compact ? <span>{groupCol ? `Group: ${groupCol.name}` : "Group"}</span> : null}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-64 p-3.5" data-testid="db-groupby-popover">
        <div className="flex flex-col gap-3">
          <span className="font-script text-lg leading-none font-bold text-ink">
            Group &amp; Layout
          </span>

          <label className="flex flex-col gap-1 text-xs text-ink-muted">
            <span>Group rows by</span>
            <select
              aria-label="Group by property"
              value={activeView.groupBy?.columnId ?? ""}
              onChange={(e) => {
                const colId = e.target.value
                void actions.updateView({
                  ...activeView,
                  groupBy: colId
                    ? {
                        columnId: colId,
                        direction: activeView.groupBy?.direction ?? "asc",
                        hideEmpty: activeView.groupBy?.hideEmpty ?? false,
                      }
                    : null,
                })
              }}
              className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-hand text-xs text-ink"
            >
              <option value="">None</option>
              {database.columns.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name} ({COLUMN_TYPE_MAP[c.columnType.type].label})
                </option>
              ))}
            </select>
          </label>

          {activeView.groupBy ? (
            <div className="flex items-center justify-between gap-2 text-xs">
              <button
                type="button"
                onClick={() =>
                  void actions.updateView({
                    ...activeView,
                    groupBy: activeView.groupBy
                      ? {
                          ...activeView.groupBy,
                          direction: activeView.groupBy.direction === "asc" ? "desc" : "asc",
                        }
                      : null,
                  })
                }
                className="inline-flex items-center gap-1 rounded-sm border border-(--ll-line-soft) bg-paper px-2 py-1 font-semibold text-ink hover:bg-hi-select"
              >
                <Icon
                  name={activeView.groupBy.direction === "asc" ? "arrow-up" : "arrow-down"}
                  size={12}
                />
                <span>{activeView.groupBy.direction === "asc" ? "Asc" : "Desc"}</span>
              </button>

              <label className="flex cursor-pointer items-center gap-1.5 text-ink-soft">
                <input
                  type="checkbox"
                  checked={activeView.groupBy.hideEmpty}
                  onChange={(e) =>
                    void actions.updateView({
                      ...activeView,
                      groupBy: activeView.groupBy
                        ? { ...activeView.groupBy, hideEmpty: e.target.checked }
                        : null,
                    })
                  }
                />
                <span>Hide empty</span>
              </label>
            </div>
          ) : null}

          {activeView.kind === "calendar" && dateColumns.length > 0 ? (
            <>
              <Separator />
              <label className="flex flex-col gap-1 text-xs text-ink-muted">
                <span>Calendar date property</span>
                <select
                  value={activeView.dateColumnId ?? dateColumns[0]?.id ?? ""}
                  onChange={(e) =>
                    void actions.updateView({
                      ...activeView,
                      dateColumnId: e.target.value || null,
                    })
                  }
                  className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-hand text-xs text-ink"
                >
                  {dateColumns.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
            </>
          ) : null}

          {activeView.kind === "gallery" && imageColumns.length > 0 ? (
            <>
              <Separator />
              <label className="flex flex-col gap-1 text-xs text-ink-muted">
                <span>Gallery cover property</span>
                <select
                  value={activeView.coverColumnId ?? imageColumns[0]?.id ?? ""}
                  onChange={(e) =>
                    void actions.updateView({
                      ...activeView,
                      coverColumnId: e.target.value || null,
                    })
                  }
                  className="h-8 rounded-sm border border-(--ll-line) bg-paper px-2 font-hand text-xs text-ink"
                >
                  {imageColumns.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
                </select>
              </label>
            </>
          ) : null}
        </div>
      </PopoverContent>
    </Popover>
  )
}

// -----------------------------------------------------------------------------
// Properties Popover (Visibility Toggle + Reorder + Quick Add Property)
// -----------------------------------------------------------------------------

function PropertiesPopover({ actions, compact }: { actions: DatabaseActions; compact: boolean }) {
  const { database, activeView } = actions
  const hiddenSet = new Set(activeView.hiddenColumnIds)
  const hiddenCount = activeView.hiddenColumnIds.length

  const toggleColumn = (colId: string) => {
    const nextHidden = hiddenSet.has(colId)
      ? activeView.hiddenColumnIds.filter((id) => id !== colId)
      : [...activeView.hiddenColumnIds, colId]
    void actions.updateView({ ...activeView, hiddenColumnIds: nextHidden })
  }

  const moveColumn = (index: number, delta: -1 | 1) => {
    const target = index + delta
    if (target < 0 || target >= database.columns.length) return
    const next = [...database.columns]
    const [item] = next.splice(index, 1)
    next.splice(target, 0, item)
    void actions.reorderColumns(next)
  }

  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant={hiddenCount > 0 ? "secondary" : "ghost"}
          size="xs"
          data-testid="db-properties-btn"
          className="h-7 px-2"
        >
          <Icon name="eye" size={13} />
          {!compact ? <span>Properties</span> : null}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="w-72 p-3.5" data-testid="db-properties-popover">
        <div className="flex flex-col gap-2.5">
          <div className="flex items-center justify-between">
            <span className="font-script text-lg leading-none font-bold text-ink">
              Properties
            </span>
            {hiddenCount > 0 ? (
              <button
                type="button"
                onClick={() => void actions.updateView({ ...activeView, hiddenColumnIds: [] })}
                className="text-xs font-semibold text-ink-you hover:underline"
              >
                Show all
              </button>
            ) : null}
          </div>

          <div className="flex max-h-60 flex-col gap-1 overflow-y-auto pe-1">
            {database.columns.map((col, idx) => {
              const hidden = hiddenSet.has(col.id)
              const isTitle = col.columnType.type === "title"
              return (
                <div
                  key={col.id}
                  className="flex items-center justify-between gap-1.5 rounded-sm border border-(--ll-line-soft)/70 bg-paper/70 px-2 py-1"
                >
                  <div className="flex min-w-0 flex-1 items-center gap-1.5">
                    <Icon
                      name={COLUMN_TYPE_MAP[col.columnType.type].icon}
                      size={13}
                      className="shrink-0 text-ink-you"
                    />
                    <span
                      className={cn(
                        "truncate text-xs font-semibold",
                        hidden ? "text-ink-muted line-through" : "text-ink",
                      )}
                    >
                      {col.name}
                    </span>
                  </div>

                  <div className="flex shrink-0 items-center gap-0.5">
                    <button
                      type="button"
                      disabled={idx === 0}
                      aria-label={`Move ${col.name} up`}
                      onClick={() => moveColumn(idx, -1)}
                      className="rounded-sm p-0.5 text-ink-muted hover:bg-paper-shade hover:text-ink disabled:opacity-30"
                    >
                      <Icon name="chevron-up" size={12} />
                    </button>
                    <button
                      type="button"
                      disabled={idx === database.columns.length - 1}
                      aria-label={`Move ${col.name} down`}
                      onClick={() => moveColumn(idx, 1)}
                      className="rounded-sm p-0.5 text-ink-muted hover:bg-paper-shade hover:text-ink disabled:opacity-30"
                    >
                      <Icon name="chevron-down" size={12} />
                    </button>
                    <button
                      type="button"
                      disabled={isTitle}
                      aria-label={hidden ? `Show ${col.name}` : `Hide ${col.name}`}
                      onClick={() => toggleColumn(col.id)}
                      className={cn(
                        "rounded-sm p-1 transition-colors disabled:opacity-35",
                        hidden
                          ? "text-ink-muted hover:bg-paper-shade hover:text-ink"
                          : "text-ink-you hover:bg-hi-select",
                      )}
                    >
                      <Icon name={hidden ? "eye-off" : "eye"} size={13} />
                    </button>
                  </div>
                </div>
              )
            })}
          </div>

          <Separator />

          <AddColumnPopover
            onAddColumn={actions.addColumn}
            align="end"
            trigger={
              <Button type="button" size="xs" variant="outline" className="w-full justify-center">
                <Icon name="plus" size={12} />
                <span>New Property</span>
              </Button>
            }
          />
        </div>
      </PopoverContent>
    </Popover>
  )
}
