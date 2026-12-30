import * as React from "react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Paper } from "@/components/ui/paper"
import { DocIcon, formatRelativeDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

export function FolderView({ folderId }: { folderId: string }): React.JSX.Element {
  const {
    folders,
    docs,
    openDoc,
    openView,
    createDoc,
    upsertFolder,
    deleteFolder,
    moveDocToFolder,
  } = useWorkspace()

  const folder = folders.find((f) => f.id === folderId) ?? null
  const [renaming, setRenaming] = React.useState(false)
  const [nameDraft, setNameDraft] = React.useState(folder?.name ?? "")
  const [subName, setSubName] = React.useState("")
  const [creatingSub, setCreatingSub] = React.useState(false)

  React.useEffect(() => {
    setNameDraft(folder?.name ?? "")
  }, [folder?.name])

  if (!folder) {
    return (
      <div className="mx-auto max-w-4xl p-6">
        <Paper stock="paper" tilt={false} className="flex flex-col items-center gap-3 p-10 text-center">
          <Icon name="folder" size={28} className="text-ink-muted" />
          <p className="font-hand text-base font-bold">Folder not found</p>
          <Button size="sm" onClick={() => openView({ kind: "all-docs" })}>
            Back to All Docs
          </Button>
        </Paper>
      </div>
    )
  }

  const subfolders = folders.filter((f) => f.parentId === folder.id)
  const folderDocs = docs.filter((d) => !d.isTemplate && d.folderId === folder.id)
  const unfiledDocs = docs.filter((d) => !d.isTemplate && d.folderId !== folder.id)

  const handleRename = async () => {
    setRenaming(false)
    if (nameDraft.trim() && nameDraft.trim() !== folder.name) {
      await upsertFolder({ id: folder.id, name: nameDraft.trim(), parentId: folder.parentId })
    }
  }

  const handleCreateSubfolder = async () => {
    if (!subName.trim()) return
    await upsertFolder({ name: subName.trim(), parentId: folder.id })
    setSubName("")
    setCreatingSub(false)
  }

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-4 p-4 sm:p-6" data-testid="view-folder">
      <Paper stock="paper" tilt={false} className="flex flex-col gap-4 p-5 sm:p-6">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line-soft pb-3">
          <div className="flex items-center gap-2.5">
            <Icon name="folder-open" size={24} className="text-ink-you" />
            {renaming ? (
              <div className="flex items-center gap-2">
                <Input
                  value={nameDraft}
                  onChange={(e) => setNameDraft(e.target.value)}
                  className="h-8 w-52"
                  autoFocus
                  onKeyDown={(e) => {
                    if (e.key === "Enter") void handleRename()
                    if (e.key === "Escape") setRenaming(false)
                  }}
                />
                <Button size="xs" onClick={() => void handleRename()}>
                  Save
                </Button>
              </div>
            ) : (
              <div>
                <button
                  type="button"
                  onClick={() => setRenaming(true)}
                  className="font-script text-3xl leading-none font-bold text-ink hover:underline"
                >
                  {folder.name}
                </button>
                <p className="text-xs text-ink-muted">
                  {subfolders.length} subfolders • {folderDocs.length} documents
                </p>
              </div>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button size="xs" variant="outline" onClick={() => setCreatingSub((v) => !v)}>
              <Icon name="folder-plus" size={14} />
              <span>New Subfolder</span>
            </Button>
            <Button
              size="xs"
              onClick={() => void createDoc({ mode: "page", folderId: folder.id })}
            >
              <Icon name="file-plus" size={14} />
              <span>New Doc Here</span>
            </Button>
            <Button
              size="xs"
              variant="destructive"
              onClick={async () => {
                await deleteFolder(folder.id)
                openView({ kind: "all-docs" })
              }}
            >
              <Icon name="trash" size={14} />
              <span>Delete Folder</span>
            </Button>
          </div>
        </div>

        {creatingSub && (
          <div className="flex items-center gap-2 rounded border border-line-soft bg-slip p-2.5">
            <Input
              value={subName}
              onChange={(e) => setSubName(e.target.value)}
              placeholder="Subfolder name…"
              className="h-8 max-w-xs"
              autoFocus
              onKeyDown={(e) => {
                if (e.key === "Enter") void handleCreateSubfolder()
              }}
            />
            <Button size="xs" onClick={() => void handleCreateSubfolder()}>
              Create
            </Button>
          </div>
        )}

        {/* Subfolders */}
        {subfolders.length > 0 && (
          <div className="grid gap-2 sm:grid-cols-3">
            {subfolders.map((sf) => (
              <button
                key={sf.id}
                type="button"
                onClick={() => openView({ kind: "folder", folderId: sf.id })}
                className="flex items-center gap-2 rounded border border-line-soft bg-pad/70 px-3 py-2 text-left font-hand font-bold text-ink hover:ll-swipe"
              >
                <Icon name="folder" size={16} className="text-ink-you" />
                <span className="truncate">{sf.name}</span>
              </button>
            ))}
          </div>
        )}

        {/* Move existing doc into folder */}
        {unfiledDocs.length > 0 && (
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="font-hand font-bold text-ink-muted">Assign existing doc:</span>
            <select
              defaultValue=""
              onChange={(e) => {
                if (e.target.value) {
                  void moveDocToFolder(e.target.value, folder.id)
                  e.target.value = ""
                }
              }}
              className="h-7 max-w-xs rounded border border-line bg-slip px-2 font-hand text-xs"
            >
              <option value="">Choose a document to move here…</option>
              {unfiledDocs.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.title || "Untitled"}
                </option>
              ))}
            </select>
          </div>
        )}

        {/* Docs inside Folder */}
        {folderDocs.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-10 text-center text-ink-muted">
            <Icon name="file" size={26} className="opacity-60" />
            <p className="font-hand text-base">No documents inside this folder yet.</p>
          </div>
        ) : (
          <div className="flex flex-col gap-2">
            {folderDocs.map((doc) => (
              <div
                key={doc.id}
                className="flex items-center justify-between gap-3 rounded border border-line-soft/70 bg-slip/60 px-3 py-2.5 hover:ll-swipe"
              >
                <button
                  type="button"
                  onClick={() => openDoc(doc.id)}
                  className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                >
                  <DocIcon
                    icon={doc.icon}
                    fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                    size={16}
                    className="shrink-0 text-ink-soft"
                  />
                  <span className="truncate font-hand font-bold text-ink">
                    {doc.title || "Untitled"}
                  </span>
                  <Badge variant="outline" size="sm">
                    {doc.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                  </Badge>
                </button>
                <div className="flex shrink-0 items-center gap-2">
                  <span className="text-xs text-ink-muted">{formatRelativeDate(doc.updatedAt)}</span>
                  <button
                    type="button"
                    title="Remove from folder"
                    onClick={() => void moveDocToFolder(doc.id, null)}
                    className="rounded p-1 text-ink-muted hover:text-ink"
                  >
                    <Icon name="x" size={13} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Paper>
    </div>
  )
}
