import * as React from "react"
import { Paper } from "@/components/ui/paper"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"

export interface FindReplaceBarProps {
  query: string
  replaceText: string
  matchCount: number
  activeMatchIndex: number
  onQueryChange: (q: string) => void
  onReplaceTextChange: (r: string) => void
  onPrev: () => void
  onNext: () => void
  onReplaceCurrent: () => void
  onReplaceAll: () => void
  onClose: () => void
}

export function FindReplaceBar({
  query,
  replaceText,
  matchCount,
  activeMatchIndex,
  onQueryChange,
  onReplaceTextChange,
  onPrev,
  onNext,
  onReplaceCurrent,
  onReplaceAll,
  onClose,
}: FindReplaceBarProps) {
  const [showReplace, setShowReplace] = React.useState(false)
  const inputRef = React.useRef<HTMLInputElement | null>(null)

  React.useEffect(() => {
    inputRef.current?.focus()
    inputRef.current?.select()
  }, [])

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault()
      onClose()
      return
    }
    if (e.key === "Enter") {
      e.preventDefault()
      if (e.shiftKey) onPrev()
      else onNext()
    }
  }

  return (
    <div
      data-testid="find-replace-bar"
      className="sticky top-2 z-(--ll-z-sticky) mb-4 flex justify-end"
    >
      <Paper
        stock="slip"
        tilt={false}
        className="flex w-full max-w-md flex-col gap-2 border border-pencil-mark/70 px-3 py-2"
      >
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            aria-label="Toggle replace"
            onClick={() => setShowReplace((v) => !v)}
            className="flex size-6 shrink-0 items-center justify-center rounded-xs text-ink-muted hover:bg-hi/30 hover:text-ink"
          >
            <Icon name={showReplace ? "chevron-down" : "chevron-right"} size={14} />
          </button>

          <div className="relative flex flex-1 items-center">
            <Icon
              name="search"
              size={14}
              className="pointer-events-none absolute start-2 text-ink-muted"
            />
            <input
              ref={inputRef}
              type="text"
              value={query}
              onChange={(e) => onQueryChange(e.target.value)}
              onKeyDown={handleKeyDown}
              placeholder="Find in page..."
              data-testid="find-input"
              className="h-7 w-full rounded-xs border border-pencil-mark/70 bg-paper ps-7 pe-2 font-hand text-sm text-ink outline-none focus:border-focus"
            />
          </div>

          <span
            data-testid="find-match-count"
            className="min-w-[58px] text-center font-mono text-xs text-ink-muted ll-num"
          >
            {query.trim()
              ? matchCount > 0
                ? `${activeMatchIndex + 1} / ${matchCount}`
                : "0 / 0"
              : ""}
          </span>

          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            aria-label="Previous match"
            disabled={matchCount === 0}
            onClick={onPrev}
          >
            <Icon name="chevron-up" size={14} />
          </Button>
          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            aria-label="Next match"
            disabled={matchCount === 0}
            onClick={onNext}
          >
            <Icon name="chevron-down" size={14} />
          </Button>
          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            aria-label="Close find bar"
            onClick={onClose}
          >
            <Icon name="x" size={14} />
          </Button>
        </div>

        {showReplace && (
          <div className="flex items-center gap-1.5 ps-7">
            <input
              type="text"
              value={replaceText}
              onChange={(e) => onReplaceTextChange(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") onClose()
                if (e.key === "Enter") {
                  e.preventDefault()
                  onReplaceCurrent()
                }
              }}
              placeholder="Replace with..."
              data-testid="replace-input"
              className="h-7 flex-1 rounded-xs border border-pencil-mark/70 bg-paper px-2 font-hand text-sm text-ink outline-none focus:border-focus"
            />
            <Button
              type="button"
              size="xs"
              variant="outline"
              disabled={matchCount === 0}
              onClick={onReplaceCurrent}
            >
              Replace
            </Button>
            <Button
              type="button"
              size="xs"
              variant="secondary"
              disabled={matchCount === 0}
              onClick={onReplaceAll}
            >
              All
            </Button>
          </div>
        )}
      </Paper>
    </div>
  )
}
