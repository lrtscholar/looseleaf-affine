import * as React from "react"
import { toast } from "sonner"

import { aiRpc } from "@/api/client"
import type { AiFeedbackRating, WorkspaceId } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { cn } from "@/lib/utils"

const QUICK_REASONS = [
  "Wrong tool",
  "Missed a note",
  "Too verbose",
  "Inaccurate",
] as const

export interface AiFeedbackBarProps {
  workspaceId: WorkspaceId
  interactionId: string
  prompt: string
  outputSummary: string
  onSaved?: () => void
}

export function AiFeedbackBar({
  workspaceId,
  interactionId,
  prompt,
  outputSummary,
  onSaved,
}: AiFeedbackBarProps): React.JSX.Element {
  const [rating, setRating] = React.useState<AiFeedbackRating | null>(null)
  const [selectedReason, setSelectedReason] = React.useState<string | null>(null)
  const [note, setNote] = React.useState("")
  const [showDownReasons, setShowDownReasons] = React.useState(false)
  const [saving, setSaving] = React.useState(false)
  const [saved, setSaved] = React.useState(false)

  React.useEffect(() => {
    setRating(null)
    setSelectedReason(null)
    setNote("")
    setShowDownReasons(false)
    setSaving(false)
    setSaved(false)
  }, [interactionId])

  const submitFeedback = async (
    nextRating: AiFeedbackRating,
    reasonTag?: string | null,
    noteText?: string | null,
  ) => {
    setSaving(true)
    try {
      await aiRpc.submitAiFeedback({
        workspaceId,
        interactionId,
        rating: nextRating,
        reasonTag: reasonTag ?? null,
        note: noteText?.trim() ? noteText.trim() : null,
        prompt,
        outputSummary: outputSummary.slice(0, 400),
      })
      setRating(nextRating)
      setSaved(true)
      onSaved?.()
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Could not save local feedback")
    } finally {
      setSaving(false)
    }
  }

  return (
    <div className="mt-2.5 flex flex-col gap-2 border-t border-dashed border-line-soft pt-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          <span className="font-type text-[11px] uppercase tracking-wide text-ink-muted">
            Feedback:
          </span>
          <button
            type="button"
            disabled={saving}
            data-testid="ai-feedback-up"
            aria-label="Thumbs up"
            aria-pressed={rating === "up"}
            onClick={() => {
              setShowDownReasons(false)
              setSelectedReason(null)
              void submitFeedback("up", null, null)
            }}
            className={cn(
              "inline-flex h-6 items-center gap-1 rounded border px-2 font-hand text-xs font-bold transition-colors disabled:opacity-50",
              rating === "up"
                ? "border-ink-you bg-sticky-blue text-ink"
                : "border-line-soft bg-paper text-ink-soft hover:border-ink hover:text-ink",
            )}
          >
            <Icon name="arrow-up" size={12} />
            <span>Up</span>
          </button>
          <button
            type="button"
            disabled={saving}
            data-testid="ai-feedback-down"
            aria-label="Thumbs down"
            aria-pressed={rating === "down"}
            onClick={() => {
              setShowDownReasons(true)
              setRating("down")
              void submitFeedback("down", selectedReason, note)
            }}
            className={cn(
              "inline-flex h-6 items-center gap-1 rounded border px-2 font-hand text-xs font-bold transition-colors disabled:opacity-50",
              rating === "down"
                ? "border-destructive bg-sticky-pink/70 text-ink"
                : "border-line-soft bg-paper text-ink-soft hover:border-ink hover:text-ink",
            )}
          >
            <Icon name="arrow-down" size={12} />
            <span>Down</span>
          </button>
        </div>

        {saved && (
          <Badge variant="outline" size="sm" className="gap-1 border-ink-you/40 text-ink-you">
            <Icon name="check" size={11} />
            <span>Saved locally</span>
          </Badge>
        )}
      </div>

      {showDownReasons && (
        <div className="flex flex-col gap-1.5 rounded border border-line-soft bg-paper/70 p-2">
          <div className="flex flex-wrap gap-1">
            {QUICK_REASONS.map((reason) => {
              const active = selectedReason === reason
              return (
                <button
                  key={reason}
                  type="button"
                  disabled={saving}
                  onClick={() => {
                    setSelectedReason(reason)
                    void submitFeedback("down", reason, note)
                  }}
                  className={cn(
                    "rounded-full border px-2 py-0.5 font-hand text-[11px] font-bold transition-colors",
                    active
                      ? "border-marker bg-marker/20 text-ink"
                      : "border-line-soft bg-slip text-ink-soft hover:border-ink hover:text-ink",
                  )}
                >
                  {reason}
                </button>
              )
            })}
          </div>
          <div className="flex items-center gap-1.5">
            <Input
              value={note}
              onChange={(e) => setNote(e.target.value)}
              placeholder="Optional local note…"
              className="h-7 flex-1 text-xs"
            />
            <Button
              size="xs"
              variant="outline"
              disabled={saving}
              onClick={() => void submitFeedback("down", selectedReason, note)}
            >
              Save
            </Button>
          </div>
        </div>
      )}
    </div>
  )
}
