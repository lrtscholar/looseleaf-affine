import * as React from "react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Icon } from "@/components/ui/icon"
import { isTauriRuntime } from "@/api/client"
import { useWorkspace } from "@/store/workspaceStore"

export function NewDocModeModal(): React.JSX.Element {
  const {
    newDocPromptOpen,
    setNewDocPromptOpen,
    templates,
    createDoc,
  } = useWorkspace()

  return (
    <Dialog open={newDocPromptOpen} onOpenChange={setNewDocPromptOpen}>
      <DialogContent stock="paper" tilt={false} className="max-w-md" data-testid="new-doc-ask-modal">
        <DialogHeader>
          <DialogTitle>Create New Document</DialogTitle>
          <DialogDescription>
            Choose whether to start on a ruled Page sheet, an infinite Edgeless whiteboard, or a workspace template.
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-2.5 sm:grid-cols-2">
          <button
            type="button"
            onClick={() => {
              setNewDocPromptOpen(false)
              void createDoc({ mode: "page" })
            }}
            className="flex flex-col items-start gap-1.5 rounded border-2 border-line-soft bg-slip p-3.5 text-left transition-colors hover:border-marker hover:bg-hi-select/25"
          >
            <Icon name="file-text" size={22} className="text-ink-you" />
            <span className="font-hand text-base font-bold text-ink">Page Document</span>
            <span className="text-xs text-ink-muted">
              Blocks, rich writing, code, math, and inline databases.
            </span>
          </button>

          <button
            type="button"
            onClick={() => {
              setNewDocPromptOpen(false)
              void createDoc({ mode: "edgeless" })
            }}
            className="flex flex-col items-start gap-1.5 rounded border-2 border-line-soft bg-slip p-3.5 text-left transition-colors hover:border-marker hover:bg-hi-select/25"
          >
            <Icon name="frame" size={22} className="text-marker" />
            <span className="font-hand text-base font-bold text-ink">Edgeless Board</span>
            <span className="text-xs text-ink-muted">
              Infinite canvas, sticky notes, shapes, connectors, mindmaps, slides.
            </span>
          </button>
        </div>

        {templates.length > 0 && (
          <div className="flex flex-col gap-1.5 border-t border-line-soft pt-3">
            <span className="font-type text-xs font-bold text-ink-muted uppercase">
              Or Start From Template
            </span>
            <div className="flex flex-wrap gap-1.5">
              {templates.map((tpl) => (
                <Button
                  key={tpl.id}
                  size="xs"
                  variant="outline"
                  onClick={() => {
                    setNewDocPromptOpen(false)
                    void createDoc({
                      title: tpl.title.replace(/\s*Template$/i, ""),
                      templateId: tpl.id,
                      mode: tpl.primaryMode,
                    })
                  }}
                >
                  <Icon name="clipboard" size={12} />
                  <span>{tpl.title}</span>
                </Button>
              ))}
            </div>
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}

export function AboutModal(): React.JSX.Element {
  const { aboutOpen, setAboutOpen } = useWorkspace()

  return (
    <Dialog open={aboutOpen} onOpenChange={setAboutOpen}>
      <DialogContent stock="paper" tilt={false} className="max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Icon name="bookmark" size={22} className="text-ink-you" />
            <span>Looseleaf AFFiNE</span>
          </DialogTitle>
          <DialogDescription>
            100% local-first hyper-merged notebook, infinite edgeless whiteboard, and multi-view relational database.
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <Badge variant="outline">Rust la-engine + SQLite FTS5</Badge>
          <Badge variant="secondary">
            {isTauriRuntime() ? "Tauri v2 Native Desktop" : "Local HTTP Server"}
          </Badge>
          <Badge variant="outline">Zero Cloud • Offline Forever</Badge>
        </div>

        <DialogFooter>
          <Button size="sm" onClick={() => setAboutOpen(false)}>
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
