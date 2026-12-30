import * as React from "react"
import { rpcExpect } from "@/api/client"
import type { BacklinkItem, DocMode } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Separator } from "@/components/ui/separator"
import { DocIconView } from "./icon-utils"

export interface BacklinksSectionProps {
  workspaceId: string
  docId: string
  revision: number
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
}

export const BacklinksSection = React.memo(function BacklinksSection({
  workspaceId,
  docId,
  revision,
  onOpenDoc,
}: BacklinksSectionProps) {
  const [backlinks, setBacklinks] = React.useState<BacklinkItem[]>([])
  const [loading, setLoading] = React.useState(false)
  const [expanded, setExpanded] = React.useState(true)

  React.useEffect(() => {
    let cancelled = false
    setLoading(true)
    rpcExpect({ op: "getBacklinks", params: { workspaceId, docId } }, "backlinks")
      .then((res) => {
        if (!cancelled) setBacklinks(res.value)
      })
      .catch(() => {
        if (!cancelled) setBacklinks([])
      })
      .finally(() => {
        if (!cancelled) setLoading(false)
      })
    return () => {
      cancelled = true
    }
  }, [workspaceId, docId, revision])

  return (
    <section data-testid="backlinks-section" className="mt-10 pt-2">
      <Separator variant="pencil" className="mb-4" />
      <button
        type="button"
        onClick={() => setExpanded((v) => !v)}
        className="flex items-center gap-2 font-hand text-sm font-bold text-ink-soft hover:text-ink"
      >
        <Icon name={expanded ? "chevron-down" : "chevron-right"} size={14} />
        <Icon name="link" size={14} className="text-ink-you" />
        <span>Backlinks</span>
        <Badge variant="outline" size="sm">
          {backlinks.length}
        </Badge>
        {loading ? <Icon name="loader-circle" size={13} className="animate-spin text-ink-muted" /> : null}
      </button>

      {expanded && (
        <div className="mt-3">
          {backlinks.length === 0 ? (
            <p className="text-sm italic text-ink-muted">
              No incoming links to this document yet. Mention it with @ or [[Title]] from another page.
            </p>
          ) : (
            <div className="grid gap-2 sm:grid-cols-2">
              {backlinks.map((bl, i) => (
                <Paper
                  key={`${bl.sourceDocId}-${bl.blockId ?? i}`}
                  stock="slip"
                  tilt={false}
                  className="group/bl flex flex-col gap-1 border border-pencil-mark/50 px-3 py-2.5 transition-colors hover:border-ink-you"
                >
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => onOpenDoc(bl.sourceDocId, { openIn: "active" })}
                      className="flex min-w-0 flex-1 items-center gap-1.5 text-start font-hand text-sm font-bold text-ink-you hover:underline"
                    >
                      <DocIconView icon={bl.sourceIcon} size={15} />
                      <span className="truncate">{bl.sourceTitle || "Untitled"}</span>
                    </button>
                    <Badge variant="ghost" size="sm">
                      {bl.kind === "embedDoc" ? "Embed" : "Mention"}
                    </Badge>
                    <button
                      type="button"
                      title="Open in Peek"
                      onClick={() => onOpenDoc(bl.sourceDocId, { openIn: "peek" })}
                      className="rounded-xs p-1 text-ink-muted opacity-0 transition-opacity group-hover/bl:opacity-100 hover:bg-hi/40 hover:text-ink"
                    >
                      <Icon name="eye" size={13} />
                    </button>
                    <button
                      type="button"
                      title="Open in New Tab"
                      onClick={() => onOpenDoc(bl.sourceDocId, { openIn: "new-tab" })}
                      className="rounded-xs p-1 text-ink-muted opacity-0 transition-opacity group-hover/bl:opacity-100 hover:bg-hi/40 hover:text-ink"
                    >
                      <Icon name="external-link" size={13} />
                    </button>
                  </div>
                  {bl.snippet ? (
                    <p className="line-clamp-2 text-xs text-ink-muted">{bl.snippet}</p>
                  ) : null}
                </Paper>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  )
})
