import * as React from "react"

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Paper } from "@/components/ui/paper"
import { DocIcon, formatRelativeDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

export function TrashView(): React.JSX.Element {
  const { trashedDocs, restoreDoc, deleteDocPermanently, emptyTrash } = useWorkspace()
  const [search, setSearch] = React.useState("")

  const filtered = React.useMemo(() => {
    const q = search.trim().toLowerCase()
    if (!q) return trashedDocs
    return trashedDocs.filter(
      (d) =>
        d.title.toLowerCase().includes(q) ||
        d.excerpt.toLowerCase().includes(q) ||
        d.tags.some((t) => t.toLowerCase().includes(q)),
    )
  }, [trashedDocs, search])

  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-4 p-4 sm:p-6" data-testid="view-trash">
      <Paper stock="paper" tilt={false} className="flex flex-col gap-4 p-5 sm:p-6">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line-soft pb-3">
          <div className="flex items-center gap-2.5">
            <Icon name="trash" size={24} className="text-destructive" />
            <div>
              <h1 className="font-script text-3xl leading-none font-bold text-ink">Trash</h1>
              <p className="text-sm text-ink-muted">
                Restore deleted pages or permanently remove them from local SQLite storage.
              </p>
            </div>
          </div>

          <AlertDialog>
            <AlertDialogTrigger asChild>
              <Button
                size="sm"
                variant="destructive"
                disabled={trashedDocs.length === 0}
                data-testid="btn-empty-trash"
              >
                <Icon name="trash" size={14} />
                <span>Empty Trash ({trashedDocs.length})</span>
              </Button>
            </AlertDialogTrigger>
            <AlertDialogContent tone="danger">
              <AlertDialogHeader>
                <AlertDialogTitle>Empty Trash permanently?</AlertDialogTitle>
                <AlertDialogDescription>
                  This will permanently delete all {trashedDocs.length} trashed documents, their blocks,
                  canvas elements, and embedded databases. This cannot be undone.
                </AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>Cancel</AlertDialogCancel>
                <AlertDialogAction
                  onClick={() => void emptyTrash()}
                  data-testid="btn-confirm-empty-trash"
                >
                  Empty Trash
                </AlertDialogAction>
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        </div>

        {trashedDocs.length > 0 && (
          <Input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search trashed documents…"
            className="max-w-sm"
            data-testid="trash-search-input"
          />
        )}

        {filtered.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-14 text-center text-ink-muted">
            <Icon name="trash" size={32} className="opacity-50" />
            <p className="font-hand text-base font-bold text-ink">
              {trashedDocs.length === 0 ? "Trash is clean and empty." : "No trashed docs match your search."}
            </p>
          </div>
        ) : (
          <div className="flex flex-col gap-2">
            {filtered.map((doc) => (
              <div
                key={doc.id}
                className="flex flex-wrap items-center justify-between gap-3 rounded border border-line-soft bg-slip/70 px-3.5 py-2.5"
              >
                <div className="flex min-w-0 items-center gap-2.5">
                  <DocIcon
                    icon={doc.icon}
                    fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                    size={16}
                    className="shrink-0 text-ink-muted"
                  />
                  <div className="min-w-0">
                    <div className="truncate font-hand font-bold text-ink">
                      {doc.title || "Untitled"}
                    </div>
                    <div className="text-xs text-ink-muted">
                      Trashed {formatRelativeDate(doc.trashedAt ?? doc.updatedAt)}
                    </div>
                  </div>
                  <Badge variant="outline" size="sm">
                    {doc.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                  </Badge>
                </div>

                <div className="flex items-center gap-2">
                  <Button
                    size="xs"
                    variant="outline"
                    onClick={() => void restoreDoc(doc.id)}
                    data-testid={`btn-restore-${doc.id}`}
                  >
                    <Icon name="rotate-ccw-clock" size={13} />
                    <span>Restore</span>
                  </Button>
                  <Button
                    size="xs"
                    variant="destructive"
                    onClick={() => void deleteDocPermanently(doc.id)}
                    data-testid={`btn-delete-perm-${doc.id}`}
                  >
                    <Icon name="x" size={13} />
                    <span>Delete Forever</span>
                  </Button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Paper>
    </div>
  )
}
