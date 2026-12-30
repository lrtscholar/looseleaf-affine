import * as React from "react"
import { toast } from "sonner"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { DocIcon, formatRelativeDate, TAG_COLOR_SWATCHES } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

export function TagsView({ initialTagId }: { initialTagId?: string | null }): React.JSX.Element {
  const { tags, docs, upsertTag, deleteTag, openDoc, createDoc } = useWorkspace()

  const [selectedTagId, setSelectedTagId] = React.useState<string | null>(
    initialTagId ?? tags[0]?.id ?? null,
  )
  const [newName, setNewName] = React.useState("")
  const [newColor, setNewColor] = React.useState(TAG_COLOR_SWATCHES[2].hex)

  React.useEffect(() => {
    if (initialTagId) setSelectedTagId(initialTagId)
  }, [initialTagId])

  const selectedTag = tags.find((t) => t.id === selectedTagId) ?? tags[0] ?? null

  const taggedDocs = React.useMemo(() => {
    if (!selectedTag) return []
    return docs.filter(
      (d) =>
        !d.isTemplate &&
        (d.tags.includes(selectedTag.name) || d.tags.includes(selectedTag.id)),
    )
  }, [docs, selectedTag])

  const handleCreateTag = async () => {
    const trimmed = newName.trim()
    if (!trimmed) return
    if (tags.some((t) => t.name.toLowerCase() === trimmed.toLowerCase())) {
      toast.info("A tag with that name already exists")
      return
    }
    const created = await upsertTag({ name: trimmed, color: newColor })
    if (created) {
      setSelectedTagId(created.id)
      setNewName("")
      toast.success(`Created tag #${created.name}`)
    }
  }

  return (
    <div
      className="mx-auto grid w-full max-w-5xl gap-5 p-4 sm:p-6 md:grid-cols-[17rem_minmax(0,1fr)]"
      data-testid="view-tags"
    >
      {/* Left Tag Palette */}
      <Paper stock="pad" tilt={false} className="flex flex-col gap-3 p-4">
        <div className="flex items-center gap-2 border-b border-line-soft pb-2">
          <Icon name="tag" size={20} className="text-ink-you" />
          <h1 className="font-script text-2xl font-bold text-ink">Tags</h1>
          <Badge variant="outline" size="sm" className="ms-auto">
            {tags.length}
          </Badge>
        </div>

        {/* Create New Tag */}
        <div className="flex flex-col gap-2 rounded border border-line-soft bg-paper/80 p-2.5">
          <Input
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            placeholder="New tag name…"
            className="h-8 text-sm"
            onKeyDown={(e) => {
              if (e.key === "Enter") void handleCreateTag()
            }}
            data-testid="input-new-tag-name"
          />
          <div className="flex flex-wrap items-center gap-1.5">
            {TAG_COLOR_SWATCHES.map((sw) => (
              <button
                key={sw.hex}
                type="button"
                title={sw.name}
                onClick={() => setNewColor(sw.hex)}
                className={cn(
                  "size-5 rounded-full border-2 transition-transform",
                  newColor === sw.hex ? "scale-110 border-ink" : "border-transparent",
                )}
                style={{ backgroundColor: sw.hex }}
              />
            ))}
          </div>
          <Button size="xs" onClick={() => void handleCreateTag()} data-testid="btn-create-tag">
            <Icon name="plus" size={12} />
            <span>Create Tag</span>
          </Button>
        </div>

        {/* Tag List */}
        <div className="flex flex-col gap-1">
          {tags.length === 0 ? (
            <p className="py-4 text-center text-xs text-ink-muted">No tags created yet.</p>
          ) : (
            tags.map((tag) => {
              const count = docs.filter(
                (d) => !d.isTemplate && (d.tags.includes(tag.name) || d.tags.includes(tag.id)),
              ).length
              const active = selectedTag?.id === tag.id
              return (
                <button
                  key={tag.id}
                  type="button"
                  onClick={() => setSelectedTagId(tag.id)}
                  className={cn(
                    "flex items-center justify-between gap-2 rounded px-2.5 py-1.5 text-left font-hand text-sm transition-colors",
                    active ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/70",
                  )}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <span
                      className="inline-block size-2.5 shrink-0 rounded-full"
                      style={{ backgroundColor: tag.color }}
                    />
                    <span className="truncate">#{tag.name}</span>
                  </span>
                  <span className="ll-num text-xs text-ink-muted">{count}</span>
                </button>
              )
            })
          )}
        </div>
      </Paper>

      {/* Right Selected Tag Detail & Docs */}
      <Paper stock="paper" tilt={false} className="flex flex-col gap-4 p-5">
        {selectedTag ? (
          <>
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line-soft pb-3">
              <div className="flex items-center gap-2.5">
                <span
                  className="inline-block size-4 rounded-full border border-ink/30"
                  style={{ backgroundColor: selectedTag.color }}
                />
                <h2 className="font-script text-3xl leading-none font-bold text-ink">
                  #{selectedTag.name}
                </h2>
                <Badge variant="outline" size="sm">
                  {taggedDocs.length} docs
                </Badge>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <Button
                  size="xs"
                  onClick={() => void createDoc({ mode: "page", tags: [selectedTag.name] })}
                >
                  <Icon name="file-plus" size={13} />
                  <span>New Tagged Doc</span>
                </Button>
                <Button
                  size="xs"
                  variant="destructive"
                  onClick={() => void deleteTag(selectedTag.id)}
                >
                  <Icon name="trash" size={13} />
                  <span>Delete Tag</span>
                </Button>
              </div>
            </div>

            {/* Recolor Swatches */}
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <span className="font-hand font-bold text-ink-muted">Tag Color:</span>
              {TAG_COLOR_SWATCHES.map((sw) => (
                <button
                  key={sw.hex}
                  type="button"
                  title={`Recolor to ${sw.name}`}
                  onClick={() =>
                    void upsertTag({ id: selectedTag.id, name: selectedTag.name, color: sw.hex })
                  }
                  className={cn(
                    "size-5 rounded-full border-2 transition-transform",
                    selectedTag.color === sw.hex ? "scale-110 border-ink" : "border-transparent",
                  )}
                  style={{ backgroundColor: sw.hex }}
                />
              ))}
            </div>

            {/* Docs matching tag */}
            {taggedDocs.length === 0 ? (
              <div className="flex flex-col items-center gap-2 py-12 text-center text-ink-muted">
                <Icon name="tag" size={26} className="opacity-60" />
                <p className="font-hand text-base font-bold text-ink">
                  No documents tagged #{selectedTag.name} yet.
                </p>
              </div>
            ) : (
              <div className="flex flex-col gap-2">
                {taggedDocs.map((doc) => (
                  <div
                    key={doc.id}
                    onClick={() => openDoc(doc.id)}
                    className="flex cursor-pointer items-center justify-between gap-3 rounded border border-line-soft/70 bg-slip/60 px-3 py-2.5 transition-colors hover:ll-swipe"
                  >
                    <div className="flex min-w-0 items-center gap-2.5">
                      <DocIcon
                        icon={doc.icon}
                        fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                        size={16}
                        className="shrink-0 text-ink-soft"
                      />
                      <div className="min-w-0">
                        <div className="truncate font-hand font-bold text-ink">
                          {doc.title || "Untitled"}
                        </div>
                        {doc.excerpt && (
                          <div className="truncate text-xs text-ink-muted">{doc.excerpt}</div>
                        )}
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      <Badge variant="outline" size="sm">
                        {doc.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                      </Badge>
                      <span className="text-xs text-ink-muted">
                        {formatRelativeDate(doc.updatedAt)}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </>
        ) : (
          <div className="flex flex-col items-center justify-center gap-2 py-16 text-center text-ink-muted">
            <Icon name="tag" size={28} />
            <p className="font-hand text-base">Select or create a tag on the left pad.</p>
          </div>
        )}
      </Paper>
    </div>
  )
}
