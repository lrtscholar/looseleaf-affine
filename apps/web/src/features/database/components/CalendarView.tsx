import * as React from "react"

import type { DbCellValue, DbRow } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import type { DatabaseActions } from "../types"
import {
  extractDateKey,
  findOptionByIdOrLabel,
  getEffectiveCell,
  getRowTitle,
  getTitleColumn,
  optionChipStyle,
  resolveCalendarDateColumn,
  toIsoDateKey,
} from "../utils"

export interface CalendarViewProps {
  actions: DatabaseActions
  initialFirstDayOfWeek?: number
}

const WEEKDAY_LABELS_SUN = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const
const WEEKDAY_LABELS_MON = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const

export function CalendarView({ actions, initialFirstDayOfWeek = 0 }: CalendarViewProps) {
  const { database, activeView, groups } = actions
  const [cursor, setCursor] = React.useState(() => {
    const now = new Date()
    return new Date(now.getFullYear(), now.getMonth(), 1)
  })
  const [weekStartsMonday, setWeekStartsMonday] = React.useState(
    initialFirstDayOfWeek === 1,
  )

  React.useEffect(() => {
    setWeekStartsMonday(initialFirstDayOfWeek === 1)
  }, [initialFirstDayOfWeek])

  const dateColumn = resolveCalendarDateColumn(database, activeView)
  const dateColumns = database.columns.filter(
    (c) =>
      c.columnType.type === "date" ||
      c.columnType.type === "createdTime" ||
      c.columnType.type === "updatedTime",
  )
  const statusColumn = database.columns.find((c) => c.columnType.type === "select")
  const titleColumn = getTitleColumn(database.columns)

  const allRows = React.useMemo(() => {
    const seen = new Map<string, DbRow>()
    for (const g of groups) {
      for (const r of g.rows) seen.set(r.id, r)
    }
    return Array.from(seen.values())
  }, [groups])

  const { rowsByDate, unscheduledRows } = React.useMemo(() => {
    const map = new Map<string, DbRow[]>()
    const undated: DbRow[] = []
    for (const row of allRows) {
      let key: string | null = null
      if (dateColumn) {
        const cell = getEffectiveCell(row, dateColumn)
        if (cell.type === "date") key = extractDateKey(cell.value.start)
        else if (cell.type === "timestamp") key = extractDateKey(cell.value)
        else if (cell.type === "text") key = extractDateKey(cell.value)
      }
      if (key) {
        const list = map.get(key) ?? []
        list.push(row)
        map.set(key, list)
      } else {
        undated.push(row)
      }
    }
    return { rowsByDate: map, unscheduledRows: undated }
  }, [allRows, dateColumn])

  const year = cursor.getFullYear()
  const month = cursor.getMonth()
  const todayKey = toIsoDateKey(new Date())

  const gridDays = React.useMemo(() => {
    const firstOfMonth = new Date(year, month, 1)
    const startDow = weekStartsMonday ? 1 : 0
    const leadingOffset = (firstOfMonth.getDay() - startDow + 7) % 7
    const gridStart = new Date(year, month, 1 - leadingOffset)
    const days: Array<{ date: Date; isoKey: string; inMonth: boolean }> = []
    for (let i = 0; i < 42; i++) {
      const d = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + i)
      days.push({
        date: d,
        isoKey: toIsoDateKey(d),
        inMonth: d.getMonth() === month,
      })
    }
    // Trim trailing week if all 7 days belong to next month
    const lastWeek = days.slice(35)
    if (lastWeek.every((d) => !d.inMonth)) {
      return days.slice(0, 35)
    }
    return days
  }, [year, month, weekStartsMonday])

  const monthLabel = cursor.toLocaleDateString(undefined, {
    month: "long",
    year: "numeric",
  })

  const handleCreateOnDay = async (isoDate: string) => {
    let targetDateCol =
      dateColumn && dateColumn.columnType.type === "date"
        ? dateColumn
        : database.columns.find((c) => c.columnType.type === "date")

    if (!targetDateCol) {
      targetDateCol = (await actions.ensureDateColumn()) ?? undefined
    }
    const cells: Record<string, DbCellValue> = {}
    if (titleColumn) {
      cells[titleColumn.id] = { type: "text", value: "New Event" }
    }
    if (targetDateCol) {
      cells[targetDateCol.id] = {
        type: "date",
        value: { start: isoDate, end: null, includeTime: false },
      }
    }
    const created = await actions.addRow(cells)
    if (created) {
      actions.openRowDetail(created.id)
    }
  }

  const handleScheduleToday = async (row: DbRow) => {
    let targetDateCol =
      dateColumn && dateColumn.columnType.type === "date"
        ? dateColumn
        : database.columns.find((c) => c.columnType.type === "date")
    if (!targetDateCol) {
      targetDateCol = (await actions.ensureDateColumn()) ?? undefined
    }
    if (!targetDateCol) return
    await actions.updateCell(row.id, targetDateCol.id, {
      type: "date",
      value: { start: todayKey, end: null, includeTime: false },
    })
  }

  const weekdayLabels = weekStartsMonday ? WEEKDAY_LABELS_MON : WEEKDAY_LABELS_SUN

  return (
    <div data-testid="db-calendar-view" className="flex flex-col gap-3">
      {/* Month Controls */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Button
            type="button"
            variant="outline"
            size="icon-sm"
            aria-label="Previous month"
            data-testid="db-calendar-prev"
            onClick={() => setCursor(new Date(year, month - 1, 1))}
          >
            <Icon name="chevron-left" size={15} />
          </Button>
          <Button
            type="button"
            variant="outline"
            size="xs"
            data-testid="db-calendar-today"
            onClick={() => {
              const now = new Date()
              setCursor(new Date(now.getFullYear(), now.getMonth(), 1))
            }}
          >
            Today
          </Button>
          <Button
            type="button"
            variant="outline"
            size="icon-sm"
            aria-label="Next month"
            data-testid="db-calendar-next"
            onClick={() => setCursor(new Date(year, month + 1, 1))}
          >
            <Icon name="chevron-right" size={15} />
          </Button>
          <h3 className="ms-1 font-script text-2xl leading-none font-bold text-ink">
            {monthLabel}
          </h3>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {dateColumns.length > 1 ? (
            <select
              aria-label="Calendar date column"
              value={dateColumn?.id ?? ""}
              onChange={(e) =>
                void actions.updateView({
                  ...activeView,
                  dateColumnId: e.target.value || null,
                })
              }
              className="h-7 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-hand text-xs text-ink"
            >
              {dateColumns.map((c) => (
                <option key={c.id} value={c.id}>
                  By: {c.name}
                </option>
              ))}
            </select>
          ) : null}

          <button
            type="button"
            data-testid="db-calendar-week-start"
            onClick={() => setWeekStartsMonday((v) => !v)}
            className="inline-flex h-7 items-center gap-1 rounded-sm border border-(--ll-line-soft) bg-slip px-2 font-hand text-xs font-semibold text-ink-soft hover:border-ink hover:text-ink"
          >
            <Icon name="calendar-days" size={12} />
            <span>Starts: {weekStartsMonday ? "Mon" : "Sun"}</span>
          </button>
        </div>
      </div>

      {/* Calendar Month Grid */}
      <Paper
        stock="paper"
        rules="none"
        tilt={false}
        className="overflow-hidden border border-(--ll-line-soft)"
      >
        <div className="grid grid-cols-7 border-b border-(--ll-line) bg-paper-shade/60">
          {weekdayLabels.map((day) => (
            <div
              key={day}
              className="border-e border-(--ll-line-soft)/50 px-2 py-1.5 text-center font-type text-xs font-bold tracking-wide text-ink-soft uppercase last:border-e-0"
            >
              {day}
            </div>
          ))}
        </div>

        <div className="grid grid-cols-7">
          {gridDays.map(({ date, isoKey, inMonth }) => {
            const dayRows = rowsByDate.get(isoKey) ?? []
            const isToday = isoKey === todayKey

            return (
              <div
                key={isoKey}
                data-testid={`db-calendar-day-${isoKey}`}
                onClick={() => void handleCreateOnDay(isoKey)}
                className={cn(
                  "group/day flex min-h-24 cursor-pointer flex-col gap-1 border-e border-b border-(--ll-line-soft)/65 p-1.5 transition-colors hover:bg-hi-select/25 [&:nth-child(7n)]:border-e-0",
                  !inMonth && "bg-paper-shade/35 opacity-60",
                  isToday && "bg-hi-select/35",
                )}
              >
                <div className="flex items-center justify-between">
                  <span
                    className={cn(
                      "ll-num inline-flex size-6 items-center justify-center rounded-full font-mono text-xs font-semibold",
                      isToday
                        ? "bg-ink text-paper"
                        : inMonth
                          ? "text-ink"
                          : "text-ink-muted",
                    )}
                  >
                    {date.getDate()}
                  </span>
                  <button
                    type="button"
                    aria-label={`Add record on ${isoKey}`}
                    onClick={(e) => {
                      e.stopPropagation()
                      void handleCreateOnDay(isoKey)
                    }}
                    className="rounded-sm p-0.5 text-ink-muted opacity-0 transition-opacity hover:bg-hi-select hover:text-ink group-hover/day:opacity-100"
                  >
                    <Icon name="calendar-plus" size={12} />
                  </button>
                </div>

                <div className="flex flex-col gap-1">
                  {dayRows.map((row) => {
                    const statusCell = statusColumn
                      ? getEffectiveCell(row, statusColumn)
                      : null
                    const statusOpt =
                      statusColumn && statusCell?.type === "select" && statusCell.value
                        ? findOptionByIdOrLabel(statusColumn, statusCell.value)
                        : undefined

                    return (
                      <button
                        key={row.id}
                        type="button"
                        data-testid={`db-calendar-event-${row.id}`}
                        onClick={(e) => {
                          e.stopPropagation()
                          actions.openRowDetail(row.id)
                        }}
                        style={
                          statusOpt
                            ? optionChipStyle(statusOpt.color)
                            : undefined
                        }
                        className={cn(
                          "w-full truncate rounded-sm border px-1.5 py-0.5 text-start font-hand text-xs font-semibold shadow-xs transition-transform hover:-translate-y-px",
                          !statusOpt &&
                            "border-(--ll-line) bg-slip text-ink hover:bg-hi-select",
                        )}
                      >
                        {getRowTitle(row, database.columns)}
                      </button>
                    )
                  })}
                </div>
              </div>
            )
          })}
        </div>
      </Paper>

      {/* Unscheduled Strip */}
      {unscheduledRows.length > 0 ? (
        <Paper
          stock="slip"
          rules="none"
          tilt={false}
          className="flex flex-col gap-2 border border-dashed border-(--ll-line) p-3"
        >
          <div className="flex items-center gap-2 text-xs font-bold text-ink-soft">
            <Icon name="calendar" size={13} className="text-ink-muted" />
            <span>Unscheduled Records</span>
            <Badge variant="outline" size="sm" className="ll-num font-mono">
              {unscheduledRows.length}
            </Badge>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {unscheduledRows.map((row) => (
              <div
                key={row.id}
                className="inline-flex items-center gap-1 rounded-sm border border-(--ll-line-soft) bg-paper px-2 py-1 text-xs"
              >
                <button
                  type="button"
                  onClick={() => actions.openRowDetail(row.id)}
                  className="font-semibold text-ink hover:underline"
                >
                  {getRowTitle(row, database.columns)}
                </button>
                <button
                  type="button"
                  title="Schedule for today"
                  onClick={() => void handleScheduleToday(row)}
                  className="ms-1 rounded-sm bg-hi-select/70 px-1.5 py-0.5 text-[10px] font-bold text-ink hover:bg-hi-select"
                >
                  + Today
                </button>
              </div>
            ))}
          </div>
        </Paper>
      ) : null}
    </div>
  )
}
