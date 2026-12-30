import * as React from "react"
import { Paper } from "@/components/ui/paper"
import { Icon } from "@/components/ui/icon"
import type { DocSummary } from "@/api/types"
import { cn } from "@/lib/utils"
import { DocIconView } from "./icon-utils"
import { isoDateOffset } from "./rich-text"

export type MentionSelection =
  | { type: "doc"; doc: DocSummary }
  | { type: "create-doc"; title: string }
  | { type: "date"; label: string; isoDate: string }

export interface MentionMenuProps {
  query: string
  trigger: "@" | "[["
  rect: { top: number; left: number }
  allDocs: DocSummary[]
  currentDocId: string
  onSelect: (selection: MentionSelection) => void
  onClose: () => void
}

export function MentionMenu({
  query,
  trigger,
  rect,
  allDocs,
  currentDocId,
  onSelect,
  onClose,
}: MentionMenuProps) {
  const [selectedIndex, setSelectedIndex] = React.useState(0)

  const items = React.useMemo<MentionSelection[]>(() => {
    const q = query.trim().toLowerCase()
    const matchingDocs = allDocs
      .filter((d) => !d.trashed && d.id !== currentDocId)
      .filter((d) => (!q ? true : d.title.toLowerCase().includes(q)))
      .slice(0, 8)
      .map<MentionSelection>((doc) => ({ type: "doc", doc }))

    const result: MentionSelection[] = [...matchingDocs]

    if (query.trim().length > 0) {
      const exactExists = allDocs.some(
        (d) => !d.trashed && d.title.trim().toLowerCase() === q,
      )
      if (!exactExists) {
        result.push({ type: "create-doc", title: query.trim() })
      }
    }

    const dates: MentionSelection[] = (
      [
        { type: "date", label: "Today", isoDate: isoDateOffset(0) },
        { type: "date", label: "Tomorrow", isoDate: isoDateOffset(1) },
        { type: "date", label: "Yesterday", isoDate: isoDateOffset(-1) },
      ] as MentionSelection[]
    ).filter((d) =>
      d.type === "date" && (!q ? true : d.label.toLowerCase().includes(q) || d.isoDate.includes(q)),
    )

    return [...result, ...dates]
  }, [allDocs, currentDocId, query])

  React.useEffect(() => {
    setSelectedIndex(0)
  }, [query])

  React.useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        e.preventDefault()
        e.stopPropagation()
        onClose()
        return
      }
      if (e.key === "ArrowDown") {
        e.preventDefault()
        e.stopPropagation()
        setSelectedIndex((prev) => (items.length ? (prev + 1) % items.length : 0))
        return
      }
      if (e.key === "ArrowUp") {
        e.preventDefault()
        e.stopPropagation()
        setSelectedIndex((prev) =>
          items.length ? (prev - 1 + items.length) % items.length : 0,
        )
        return
      }
      if (e.key === "Enter") {
        e.preventDefault()
        e.stopPropagation()
        const picked = items[selectedIndex]
        if (picked) onSelect(picked)
      }
    }
    window.addEventListener("keydown", onKeyDown, true)
    return () => window.removeEventListener("keydown", onKeyDown, true)
  }, [items, onClose, onSelect, selectedIndex])

  const posStyle = React.useMemo<React.CSSProperties>(() => {
    const menuW = 320
    const menuH = 290
    const vw = typeof window !== "undefined" ? window.innerWidth : 1200
    const vh = typeof window !== "undefined" ? window.innerHeight : 800
    const left = Math.max(12, Math.min(rect.left, vw - menuW - 12))
    const fitsBelow = rect.top + menuH < vh - 16
    const top = fitsBelow ? rect.top : Math.max(12, rect.top - menuH - 28)
    return { top, left }
  }, [rect])

  return (
    <div
      data-testid="mention-menu"
      role="listbox"
      aria-label="Link doc or insert date"
      style={posStyle}
      className="fixed z-(--ll-z-popover) w-[min(320px,calc(100vw-24px))]"
      onMouseDown={(e) => e.preventDefault()}
    >
      <Paper stock="slip" tilt={false} className="overflow-hidden border border-pencil-mark/60 p-0">
        <div className="flex items-center justify-between border-b border-line-soft px-3 py-1.5 text-xs text-ink-muted">
          <span className="flex items-center gap-1.5 font-type">
            <Icon name="link" size={12} />
            Link doc or date ({trigger}
            {query})
          </span>
          <span className="font-mono text-[11px]">Enter · Esc</span>
        </div>

        <div className="max-h-[240px] overflow-y-auto p-1.5">
          {items.length === 0 ? (
            <div className="px-3 py-6 text-center text-sm text-ink-muted">
              No matching documents
            </div>
          ) : (
            items.map((item, idx) => {
              const active = idx === selectedIndex
              if (item.type === "doc") {
                return (
                  <button
                    key={`doc-${item.doc.id}`}
                    type="button"
                    role="option"
                    aria-selected={active}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => onSelect(item)}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-xs px-2.5 py-1.5 text-start text-sm transition-colors",
                      active ? "bg-hi/65 font-bold text-ink" : "text-ink hover:bg-hi/30",
                    )}
                  >
                    <DocIconView icon={item.doc.icon} size={15} className="text-ink-you" />
                    <span className="min-w-0 flex-1 truncate">{item.doc.title || "Untitled"}</span>
                    <span className="shrink-0 font-type text-[11px] uppercase text-ink-muted">
                      {item.doc.primaryMode}
                    </span>
                  </button>
                )
              }

              if (item.type === "create-doc") {
                return (
                  <button
                    key="create-doc"
                    type="button"
                    role="option"
                    aria-selected={active}
                    data-testid="mention-create-doc"
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => onSelect(item)}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-xs px-2.5 py-1.5 text-start text-sm transition-colors",
                      active ? "bg-hi/65 font-bold text-ink-you" : "text-ink-you hover:bg-hi/30",
                    )}
                  >
                    <Icon name="file-plus" size={15} />
                    <span className="min-w-0 flex-1 truncate">
                      Create new doc &ldquo;{item.title}&rdquo;
                    </span>
                  </button>
                )
              }

              return (
                <button
                  key={`date-${item.label}`}
                  type="button"
                  role="option"
                  aria-selected={active}
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => onSelect(item)}
                  className={cn(
                    "flex w-full items-center gap-2 rounded-xs px-2.5 py-1.5 text-start text-sm transition-colors",
                    active ? "bg-hi/65 font-bold text-ink" : "text-ink hover:bg-hi/30",
                  )}
                >
                  <Icon name="calendar" size={15} className="text-marker" />
                  <span className="min-w-0 flex-1 truncate">{item.label}</span>
                  <span className="shrink-0 font-mono text-xs text-ink-muted">{item.isoDate}</span>
                </button>
              )
            })
          )}
        </div>
      </Paper>
    </div>
  )
}
