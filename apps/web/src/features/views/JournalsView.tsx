import * as React from "react"

import { rpcExpect } from "@/api/client"
import type { DocSummary } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { formatIsoDate, formatRelativeDate, todayIsoDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

const WEEKDAYS_SUN = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
const WEEKDAYS_MON = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]

export function JournalsView(): React.JSX.Element {
  const {
    activeWorkspaceId,
    activeWorkspace,
    openJournalForDate,
    openTodayJournal,
    openDoc,
    openSettings,
  } = useWorkspace()

  const today = todayIsoDate()
  const now = new Date()
  const [viewYear, setViewYear] = React.useState(now.getFullYear())
  const [viewMonth, setViewMonth] = React.useState(now.getMonth() + 1) // 1..12
  const [monthJournals, setMonthJournals] = React.useState<DocSummary[]>([])
  const [loadingMonth, setLoadingMonth] = React.useState(false)

  const firstDayOfWeek = activeWorkspace?.settings.calendarFirstDayOfWeek === 1 ? 1 : 0
  const weekdayHeaders = firstDayOfWeek === 1 ? WEEKDAYS_MON : WEEKDAYS_SUN

  React.useEffect(() => {
    if (!activeWorkspaceId) return
    let cancelled = false
    setLoadingMonth(true)
    rpcExpect(
      {
        op: "listJournalsByMonth",
        params: { workspaceId: activeWorkspaceId, year: viewYear, month: viewMonth },
      },
      "docs",
    )
      .then((res) => {
        if (!cancelled) setMonthJournals(res.value)
      })
      .catch(() => {
        if (!cancelled) setMonthJournals([])
      })
      .finally(() => {
        if (!cancelled) setLoadingMonth(false)
      })
    return () => {
      cancelled = true
    }
  }, [activeWorkspaceId, viewYear, viewMonth])

  const journalByDate = React.useMemo(() => {
    const m = new Map<string, DocSummary>()
    for (const doc of monthJournals) {
      if (doc.journalDate) m.set(doc.journalDate, doc)
    }
    return m
  }, [monthJournals])

  const monthLabel = React.useMemo(() => {
    const d = new Date(viewYear, viewMonth - 1, 1)
    return d.toLocaleDateString(undefined, { month: "long", year: "numeric" })
  }, [viewYear, viewMonth])

  const calendarCells = React.useMemo(() => {
    const first = new Date(viewYear, viewMonth - 1, 1)
    const daysInMonth = new Date(viewYear, viewMonth, 0).getDate()
    const rawDow = first.getDay() // 0 = Sun .. 6 = Sat
    const offset = firstDayOfWeek === 1 ? (rawDow + 6) % 7 : rawDow

    const cells: Array<{ date: string | null; day: number | null }> = []
    for (let i = 0; i < offset; i++) {
      cells.push({ date: null, day: null })
    }
    for (let d = 1; d <= daysInMonth; d++) {
      cells.push({
        date: formatIsoDate(new Date(viewYear, viewMonth - 1, d)),
        day: d,
      })
    }
    while (cells.length % 7 !== 0) {
      cells.push({ date: null, day: null })
    }
    return cells
  }, [viewYear, viewMonth, firstDayOfWeek])

  const prevMonth = () => {
    if (viewMonth === 1) {
      setViewYear((y) => y - 1)
      setViewMonth(12)
    } else {
      setViewMonth((m) => m - 1)
    }
  }

  const nextMonth = () => {
    if (viewMonth === 12) {
      setViewYear((y) => y + 1)
      setViewMonth(1)
    } else {
      setViewMonth((m) => m + 1)
    }
  }

  const jumpToCurrentMonth = () => {
    const d = new Date()
    setViewYear(d.getFullYear())
    setViewMonth(d.getMonth() + 1)
  }

  return (
    <div className="mx-auto grid w-full max-w-5xl gap-5 p-4 sm:p-6 lg:grid-cols-[minmax(0,1fr)_19rem]" data-testid="view-journals">
      {/* Main Looseleaf Calendar Sheet */}
      <Paper stock="paper" tilt={false} className="flex flex-col gap-5 p-5 sm:p-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Icon name="calendar-days" size={24} className="text-ink-you" />
            <div>
              <h1 className="font-script text-3xl leading-none font-bold text-ink">Daily Journals</h1>
              <p className="text-sm text-ink-muted">
                Click any date to open or create that day&rsquo;s journal page.
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <Button
              size="sm"
              onClick={() => void openTodayJournal()}
              data-testid="btn-jump-to-today"
            >
              <Icon name="calendar-check" size={14} />
              <span>Jump to Today ({today})</span>
            </Button>
          </div>
        </div>

        {/* Month Navigation Bar */}
        <div className="flex items-center justify-between border-y border-line-soft py-2.5">
          <Button size="icon-sm" variant="outline" onClick={prevMonth} aria-label="Previous month">
            <Icon name="chevron-left" size={16} />
          </Button>

          <div className="flex items-center gap-2">
            <h2 className="font-script text-2xl font-bold text-ink">{monthLabel}</h2>
            <button
              type="button"
              onClick={jumpToCurrentMonth}
              className="rounded px-2 py-0.5 font-hand text-xs font-bold text-link hover:ll-swipe"
            >
              This Month
            </button>
          </div>

          <Button size="icon-sm" variant="outline" onClick={nextMonth} aria-label="Next month">
            <Icon name="chevron-right" size={16} />
          </Button>
        </div>

        {/* Weekday Headers */}
        <div className="grid grid-cols-7 gap-1.5 text-center">
          {weekdayHeaders.map((day) => (
            <div key={day} className="py-1 font-type text-xs font-bold tracking-wider text-ink-muted uppercase">
              {day}
            </div>
          ))}

          {/* Calendar Day Cells */}
          {calendarCells.map((cell, idx) => {
            if (!cell.date || cell.day === null) {
              return <div key={`empty-${idx}`} className="h-16 rounded bg-paper-shade/25 sm:h-20" />
            }
            const entry = journalByDate.get(cell.date)
            const isToday = cell.date === today
            return (
              <button
                key={cell.date}
                type="button"
                onClick={() => void openJournalForDate(cell.date!)}
                data-testid={`journal-day-${cell.date}`}
                className={cn(
                  "group relative flex h-16 flex-col items-start justify-between rounded border p-2 text-left transition-all sm:h-20",
                  isToday
                    ? "border-2 border-marker bg-hi-select/35 shadow-xs"
                    : "border-line-soft bg-slip/70 hover:border-ink hover:bg-hi-select/20",
                )}
              >
                <div className="flex w-full items-center justify-between">
                  <span
                    className={cn(
                      "ll-num font-hand text-base leading-none font-bold",
                      isToday ? "text-marker" : "text-ink",
                    )}
                  >
                    {cell.day}
                  </span>
                  {entry && (
                    <span
                      title={`Journal entry: ${entry.title}`}
                      className="inline-flex items-center justify-center text-ink-you"
                    >
                      <Icon name="dot" size={18} />
                    </span>
                  )}
                </div>

                {entry ? (
                  <span className="line-clamp-2 w-full text-[11px] leading-tight text-ink-soft">
                    {entry.excerpt || `${entry.wordCount} words`}
                  </span>
                ) : (
                  <span className="text-[11px] text-ink-muted opacity-0 transition-opacity group-hover:opacity-100">
                    + Write
                  </span>
                )}
              </button>
            )
          })}
        </div>
      </Paper>

      {/* Side Slip: Month Entries & Journal Template Shortcut */}
      <Paper stock="pad" tilt={false} className="flex flex-col gap-4 p-4">
        <div className="flex items-center justify-between border-b border-line-soft pb-2">
          <h3 className="font-script text-xl font-bold text-ink">Entries in {monthLabel}</h3>
          <Badge variant="outline" size="sm">
            {monthJournals.length}
          </Badge>
        </div>

        {loadingMonth ? (
          <div className="flex items-center gap-2 py-4 text-sm text-ink-muted">
            <Icon name="loader-circle" size={16} className="animate-spin" />
            <span>Loading month…</span>
          </div>
        ) : monthJournals.length === 0 ? (
          <p className="py-4 text-sm text-ink-muted">
            No journal pages yet for this month. Tap any day on the calendar to start writing.
          </p>
        ) : (
          <div className="flex flex-col gap-2">
            {monthJournals
              .slice()
              .sort((a, b) => (b.journalDate ?? "").localeCompare(a.journalDate ?? ""))
              .map((doc) => (
                <button
                  key={doc.id}
                  type="button"
                  onClick={() => openDoc(doc.id)}
                  className="flex flex-col gap-0.5 rounded border border-line-soft bg-paper/80 px-3 py-2 text-left transition-colors hover:ll-swipe"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-hand text-sm font-bold text-ink">{doc.title}</span>
                    <span className="text-[11px] text-ink-muted">{formatRelativeDate(doc.updatedAt)}</span>
                  </div>
                  {doc.excerpt && (
                    <span className="line-clamp-2 text-xs text-ink-soft">{doc.excerpt}</span>
                  )}
                </button>
              ))}
          </div>
        )}

        <div className="mt-auto border-t border-line-soft pt-3">
          <button
            type="button"
            onClick={() => openSettings("templates")}
            className="inline-flex items-center gap-1.5 font-hand text-xs font-bold text-link hover:underline"
          >
            <Icon name="clipboard" size={13} />
            <span>Configure Default Journal Template</span>
          </button>
        </div>
      </Paper>
    </div>
  )
}
