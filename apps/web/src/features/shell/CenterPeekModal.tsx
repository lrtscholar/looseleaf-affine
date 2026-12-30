import * as React from "react"

import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Icon } from "@/components/ui/icon"
import { DocSurface } from "@/features/shell/DocWorkspacePane"
import { DocIcon } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

export function CenterPeekModal(): React.JSX.Element {
  const { peekDocId, closePeek, docBundles, docs, openDoc, openInSplitView } = useWorkspace()

  const summary = peekDocId ? docs.find((d) => d.id === peekDocId) : null
  const bundle = peekDocId ? docBundles[peekDocId] : null
  const title = bundle?.doc.meta.title ?? summary?.title ?? "Document Preview"
  const icon = bundle?.doc.meta.icon ?? summary?.icon ?? null

  return (
    <Dialog open={peekDocId !== null} onOpenChange={(open) => !open && closePeek()}>
      <DialogContent
        stock="paper"
        tilt={false}
        showCloseButton={true}
        data-testid="center-peek-modal"
        className="flex h-[84dvh] max-w-4xl flex-col gap-0 overflow-hidden p-0"
      >
        <DialogHeader className="sr-only">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription>Center Peek preview and live editor</DialogDescription>
        </DialogHeader>

        {/* Peek Header Bar */}
        <div className="flex items-center justify-between gap-2 border-b border-line-soft bg-slip/90 px-4 py-2.5 pr-12">
          <div className="flex min-w-0 items-center gap-2">
            <DocIcon icon={icon} fallback="file-text" size={16} className="shrink-0 text-ink-you" />
            <span className="truncate font-hand text-sm font-bold text-ink">{title}</span>
            <span className="rounded bg-hi-select/60 px-1.5 py-0.5 font-type text-[11px] font-bold text-ink">
              Center Peek
            </span>
          </div>

          {peekDocId && (
            <div className="flex shrink-0 items-center gap-1.5">
              <Button
                size="xs"
                variant="outline"
                onClick={() => {
                  const id = peekDocId
                  closePeek()
                  openInSplitView({ kind: "doc", docId: id })
                }}
              >
                <Icon name="layout-dashboard" size={13} />
                <span>Split</span>
              </Button>
              <Button
                size="xs"
                onClick={() => {
                  const id = peekDocId
                  closePeek()
                  openDoc(id, { openIn: "active" })
                }}
              >
                <Icon name="arrow-up-right" size={13} />
                <span>Open Full</span>
              </Button>
            </div>
          )}
        </div>

        {/* Live Doc Editor / Canvas */}
        <div className="min-h-0 flex-1 overflow-hidden">
          {peekDocId && <DocSurface docId={peekDocId} isPrimary={false} />}
        </div>
      </DialogContent>
    </Dialog>
  )
}
