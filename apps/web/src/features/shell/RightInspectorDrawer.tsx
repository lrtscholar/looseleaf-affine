import * as React from "react"
import { toast } from "sonner"

import type {
  CustomPropertyDef,
  CustomPropertyType,
  CustomPropertyValue,
  DocSnapshotMeta,
  PaperStock,
} from "@/api/types"
import { Annotate } from "@/components/ui/annotate"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon, type IconName } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { StickyNote, StickyNoteContent, StickyNoteFooter } from "@/components/ui/sticky-note"
import { Switch } from "@/components/ui/switch"
import { cn } from "@/lib/utils"
import {
  DocIcon,
  extractDocFrames,
  extractDocHeadings,
  extractOutgoingDocLinks,
  formatFullDateTime,
  formatRelativeDate,
  PAPER_STOCK_CHOICES,
  TAG_COLOR_SWATCHES,
} from "@/store/iconSafety"
import { type InspectorTab, useWorkspace } from "@/store/workspaceStore"

const INSPECTOR_TABS: ReadonlyArray<{ id: InspectorTab; label: string; icon: IconName }> = [
  { id: "info", label: "Info", icon: "info" },
  { id: "outline", label: "Outline", icon: "list" },
  { id: "frames", label: "Frames", icon: "frame" },
  { id: "links", label: "Links", icon: "link" },
  { id: "comments", label: "Notes", icon: "message-square" },
]

export function RightInspectorDrawer(): React.JSX.Element | null {
  const {
    activeWorkspace,
    activeDocId,
    activeDocBundle,
    docs,
    tags,
    folders,
    inspectorOpen,
    setInspectorOpen,
    inspectorTab,
    setInspectorTab,
    updateDocMeta,
    setDocMode,
    toggleFavorite,
    upsertTag,
    upsertCustomPropertyDef,
    openDoc,
    scrollToBlock,
    requestPresentation,
    addComment,
    replyComment,
    resolveComment,
    deleteComment,
    createSnapshot,
    listSnapshots,
    restoreSnapshot,
  } = useWorkspace()

  const [newTagInput, setNewTagInput] = React.useState("")
  const [addingProp, setAddingProp] = React.useState(false)
  const [newPropName, setNewPropName] = React.useState("")
  const [newPropType, setNewPropType] = React.useState<CustomPropertyType>("text")

  const [commentDraft, setCommentDraft] = React.useState("")
  const [commentFilter, setCommentFilter] = React.useState<"all" | "open" | "resolved">("all")
  const [replyTargetId, setReplyTargetId] = React.useState<string | null>(null)
  const [replyDraft, setReplyDraft] = React.useState("")

  const [snapshots, setSnapshots] = React.useState<DocSnapshotMeta[]>([])

  React.useEffect(() => {
    if (inspectorOpen && inspectorTab === "info" && activeDocId) {
      void listSnapshots(activeDocId).then(setSnapshots)
    }
  }, [inspectorOpen, inspectorTab, activeDocId, listSnapshots])

  if (!inspectorOpen) return null

  const doc = activeDocBundle?.doc ?? null
  const backlinks = activeDocBundle?.backlinks ?? []
  const headings = doc ? extractDocHeadings(doc) : []
  const frames = doc ? extractDocFrames(doc) : []
  const outgoingLinks = doc ? extractOutgoingDocLinks(doc, docs) : []
  const customPropDefs = activeWorkspace?.customProperties ?? []

  const toggleDocTag = async (tagName: string) => {
    if (!doc) return
    const exists = doc.meta.tags.includes(tagName)
    const nextTags = exists
      ? doc.meta.tags.filter((t) => t !== tagName)
      : [...doc.meta.tags, tagName]
    await updateDocMeta(doc.id, { tags: nextTags })
  }

  const handleQuickAddTag = async () => {
    if (!doc || !newTagInput.trim()) return
    const name = newTagInput.trim()
    if (!tags.some((t) => t.name.toLowerCase() === name.toLowerCase())) {
      const color = TAG_COLOR_SWATCHES[tags.length % TAG_COLOR_SWATCHES.length].hex
      await upsertTag({ name, color })
    }
    if (!doc.meta.tags.includes(name)) {
      await updateDocMeta(doc.id, { tags: [...doc.meta.tags, name] })
    }
    setNewTagInput("")
  }

  const handleAddWorkspaceProperty = async () => {
    const trimmed = newPropName.trim()
    if (!trimmed) return
    const def: CustomPropertyDef = {
      id: `prop-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`,
      name: trimmed,
      propertyType: newPropType,
      icon: null,
      order: customPropDefs.length,
    }
    await upsertCustomPropertyDef(def)
    setNewPropName("")
    setAddingProp(false)
    toast.success(`Added workspace property "${trimmed}"`)
  }

  const updateCustomPropValue = async (propId: string, value: CustomPropertyValue) => {
    if (!doc) return
    await updateDocMeta(doc.id, {
      properties: {
        ...doc.meta.properties,
        [propId]: value,
      },
    })
  }

  const filteredComments = (doc?.comments ?? []).filter((c) => {
    if (commentFilter === "open") return !c.resolved
    if (commentFilter === "resolved") return c.resolved
    return true
  })

  return (
    <aside
      data-testid="right-inspector"
      className="flex h-full w-80 shrink-0 flex-col border-l border-line-soft bg-slip text-foreground shadow-slip max-md:fixed max-md:inset-y-0 max-md:right-0 max-md:z-50 max-md:w-[88vw] max-md:max-w-xs"
    >
      {/* Inspector Header & Tab Strip */}
      <div className="flex flex-col border-b border-line-soft bg-paper-shade/40">
        <div className="flex items-center justify-between px-3 pt-2.5 pb-1.5">
          <span className="font-script text-xl leading-none font-bold text-ink">
            Document Slip
          </span>
          <button
            type="button"
            onClick={() => setInspectorOpen(false)}
            className="rounded p-1 text-ink-muted hover:bg-paper hover:text-ink"
            aria-label="Close inspector"
          >
            <Icon name="x" size={15} />
          </button>
        </div>

        <div className="grid grid-cols-5 gap-0.5 px-1.5 pb-1.5">
          {INSPECTOR_TABS.map((t) => {
            const active = inspectorTab === t.id
            const badgeCount =
              t.id === "comments"
                ? doc?.comments.filter((c) => !c.resolved).length
                : t.id === "links"
                  ? backlinks.length + outgoingLinks.length
                  : t.id === "frames"
                    ? frames.length
                    : undefined
            return (
              <button
                key={t.id}
                type="button"
                data-testid={`inspector-tab-${t.id}`}
                onClick={() => setInspectorTab(t.id)}
                className={cn(
                  "flex flex-col items-center gap-0.5 rounded px-1 py-1.5 font-hand text-[11px] font-bold transition-colors",
                  active
                    ? "ll-swipe text-ink"
                    : "text-ink-muted hover:bg-paper/70 hover:text-ink",
                )}
              >
                <span className="relative">
                  <Icon name={t.icon} size={14} />
                  {badgeCount !== undefined && badgeCount > 0 && (
                    <span className="absolute -top-1.5 -right-2.5 rounded-full bg-marker px-1 text-[9px] leading-tight text-primary-foreground">
                      {badgeCount}
                    </span>
                  )}
                </span>
                <span>{t.label}</span>
              </button>
            )
          })}
        </div>
      </div>

      {/* Inspector Body */}
      <div className="flex-1 overflow-y-auto p-3.5">
        {!doc ? (
          <div className="flex flex-col items-center gap-2 py-12 text-center text-sm text-ink-muted">
            <Icon name="file-text" size={24} className="opacity-60" />
            <p className="font-hand">Open a document to inspect its properties, outline, frames, links, and notes.</p>
          </div>
        ) : inspectorTab === "info" ? (
          <div className="flex flex-col gap-4 text-sm">
            {/* Timestamps & Stats */}
            <div className="grid grid-cols-2 gap-2 rounded border border-line-soft bg-paper/80 p-2.5 text-xs">
              <div>
                <div className="text-ink-muted">Created</div>
                <div className="font-bold text-ink">{formatFullDateTime(doc.meta.createdAt)}</div>
              </div>
              <div>
                <div className="text-ink-muted">Updated</div>
                <div className="font-bold text-ink">{formatRelativeDate(doc.meta.updatedAt)}</div>
              </div>
              <div>
                <div className="text-ink-muted">Blocks</div>
                <div className="ll-num font-bold text-ink">{Object.keys(doc.blocks).length}</div>
              </div>
              <div>
                <div className="text-ink-muted">Canvas Items</div>
                <div className="ll-num font-bold text-ink">{Object.keys(doc.elements).length}</div>
              </div>
            </div>

            {/* Mode & Quick Switches */}
            <div className="flex flex-col gap-2">
              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Primary Mode</span>
                <div className="flex gap-1">
                  <Button
                    size="xs"
                    variant={doc.meta.primaryMode === "page" ? "default" : "outline"}
                    onClick={() => void setDocMode(doc.id, "page")}
                  >
                    Page
                  </Button>
                  <Button
                    size="xs"
                    variant={doc.meta.primaryMode === "edgeless" ? "default" : "outline"}
                    onClick={() => void setDocMode(doc.id, "edgeless")}
                  >
                    Edgeless
                  </Button>
                </div>
              </div>

              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Full Width</span>
                <Switch
                  checked={
                    doc.meta.fullWidth ?? activeWorkspace?.settings.fullWidthDefault ?? false
                  }
                  onCheckedChange={(checked) => void updateDocMeta(doc.id, { fullWidth: checked })}
                />
              </div>

              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Favorite</span>
                <Switch
                  checked={doc.meta.favorite}
                  onCheckedChange={() =>
                    void toggleFavorite({ kind: "doc", docId: doc.id })
                  }
                />
              </div>

              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Use as Template</span>
                <Switch
                  checked={doc.meta.isTemplate}
                  onCheckedChange={(checked) => void updateDocMeta(doc.id, { isTemplate: checked })}
                />
              </div>

              <div className="flex items-center justify-between gap-2">
                <span className="font-hand font-bold text-ink">Folder</span>
                <select
                  value={doc.meta.folderId ?? ""}
                  onChange={(e) =>
                    void updateDocMeta(doc.id, { folderId: e.target.value || null })
                  }
                  className="h-7 max-w-[160px] rounded border border-line bg-paper px-2 font-hand text-xs"
                >
                  <option value="">Workspace Root</option>
                  {folders.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            {/* Paper Stock Override */}
            <div className="flex flex-col gap-1.5 border-t border-line-soft pt-3">
              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Paper Stock Override</span>
                {doc.meta.paperStock && (
                  <button
                    type="button"
                    onClick={() => void updateDocMeta(doc.id, { paperStock: null })}
                    className="text-xs font-bold text-link hover:underline"
                  >
                    Use Default
                  </button>
                )}
              </div>
              <div className="grid grid-cols-4 gap-1.5">
                {PAPER_STOCK_CHOICES.map((choice) => {
                  const selected = doc.meta.paperStock === choice.stock
                  return (
                    <button
                      key={choice.stock}
                      type="button"
                      title={choice.label}
                      onClick={() =>
                        void updateDocMeta(doc.id, { paperStock: choice.stock as PaperStock })
                      }
                      className={cn(
                        "flex flex-col items-center gap-0.5 rounded border p-1 text-[10px]",
                        selected ? "border-2 border-marker bg-hi-select/30 font-bold" : "border-line-soft bg-paper",
                      )}
                    >
                      <span
                        className="h-5 w-full rounded-xs border border-line"
                        style={{ backgroundColor: choice.swatchBg }}
                      />
                      <span className="w-full truncate text-center">{choice.label.split(" ")[0]}</span>
                    </button>
                  )
                })}
              </div>
            </div>

            {/* Tags Editor */}
            <div className="flex flex-col gap-2 border-t border-line-soft pt-3">
              <span className="font-hand font-bold text-ink">Tags</span>
              <div className="flex flex-wrap gap-1">
                {tags.map((tag) => {
                  const active = doc.meta.tags.includes(tag.name)
                  return (
                    <button
                      key={tag.id}
                      type="button"
                      onClick={() => void toggleDocTag(tag.name)}
                      className={cn(
                        "inline-flex items-center gap-1 rounded border px-2 py-0.5 text-xs transition-colors",
                        active
                          ? "ll-swipe border-ink font-bold text-ink"
                          : "border-line-soft bg-paper text-ink-muted hover:border-ink",
                      )}
                    >
                      <span
                        className="size-2 rounded-full"
                        style={{ backgroundColor: tag.color }}
                      />
                      <span>#{tag.name}</span>
                    </button>
                  )
                })}
              </div>
              <div className="flex items-center gap-1.5">
                <Input
                  value={newTagInput}
                  onChange={(e) => setNewTagInput(e.target.value)}
                  placeholder="Add tag…"
                  className="h-7 text-xs"
                  onKeyDown={(e) => {
                    if (e.key === "Enter") void handleQuickAddTag()
                  }}
                />
                <Button size="xs" variant="outline" onClick={() => void handleQuickAddTag()}>
                  Add
                </Button>
              </div>
            </div>

            {/* Custom Workspace Properties */}
            <div className="flex flex-col gap-2 border-t border-line-soft pt-3">
              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Custom Properties</span>
                <button
                  type="button"
                  onClick={() => setAddingProp((v) => !v)}
                  className="inline-flex items-center gap-0.5 text-xs font-bold text-link hover:underline"
                  data-testid="btn-add-workspace-property"
                >
                  <Icon name="plus" size={12} />
                  <span>Add Property</span>
                </button>
              </div>

              {addingProp && (
                <div className="flex flex-col gap-1.5 rounded border border-line-soft bg-paper p-2">
                  <Input
                    value={newPropName}
                    onChange={(e) => setNewPropName(e.target.value)}
                    placeholder="Property name…"
                    className="h-7 text-xs"
                    autoFocus
                  />
                  <div className="flex items-center gap-1.5">
                    <select
                      value={newPropType}
                      onChange={(e) => setNewPropType(e.target.value as CustomPropertyType)}
                      className="h-7 flex-1 rounded border border-line bg-slip px-1.5 font-hand text-xs"
                    >
                      <option value="text">Text</option>
                      <option value="number">Number</option>
                      <option value="checkbox">Checkbox</option>
                      <option value="date">Date</option>
                      <option value="tags">Tags</option>
                    </select>
                    <Button size="xs" onClick={() => void handleAddWorkspaceProperty()}>
                      Save
                    </Button>
                  </div>
                </div>
              )}

              {customPropDefs.length === 0 ? (
                <p className="text-xs text-ink-muted">No workspace properties yet.</p>
              ) : (
                <div className="flex flex-col gap-2">
                  {customPropDefs.map((def) => {
                    const current = doc.meta.properties[def.id]
                    return (
                      <div key={def.id} className="flex flex-col gap-0.5">
                        <label className="text-xs font-bold text-ink-soft">{def.name}</label>
                        {def.propertyType === "checkbox" ? (
                          <div className="flex items-center gap-2">
                            <Switch
                              size="sm"
                              checked={current?.type === "checkbox" ? current.value : false}
                              onCheckedChange={(checked) =>
                                void updateCustomPropValue(def.id, {
                                  type: "checkbox",
                                  value: checked,
                                })
                              }
                            />
                            <span className="text-xs text-ink-muted">
                              {current?.type === "checkbox" && current.value ? "Yes" : "No"}
                            </span>
                          </div>
                        ) : def.propertyType === "number" ? (
                          <input
                            type="number"
                            value={current?.type === "number" ? current.value : ""}
                            onChange={(e) =>
                              void updateCustomPropValue(def.id, {
                                type: "number",
                                value: Number(e.target.value) || 0,
                              })
                            }
                            className="h-7 rounded border border-line bg-paper px-2 font-hand text-xs"
                          />
                        ) : def.propertyType === "date" ? (
                          <input
                            type="date"
                            value={current?.type === "date" ? current.value : ""}
                            onChange={(e) =>
                              void updateCustomPropValue(def.id, {
                                type: "date",
                                value: e.target.value,
                              })
                            }
                            className="h-7 rounded border border-line bg-paper px-2 font-hand text-xs"
                          />
                        ) : def.propertyType === "tags" ? (
                          <input
                            type="text"
                            value={current?.type === "tags" ? current.value.join(", ") : ""}
                            placeholder="tag1, tag2"
                            onChange={(e) =>
                              void updateCustomPropValue(def.id, {
                                type: "tags",
                                value: e.target.value
                                  .split(",")
                                  .map((s) => s.trim())
                                  .filter(Boolean),
                              })
                            }
                            className="h-7 rounded border border-line bg-paper px-2 font-hand text-xs"
                          />
                        ) : (
                          <input
                            type="text"
                            value={current?.type === "text" ? current.value : ""}
                            onChange={(e) =>
                              void updateCustomPropValue(def.id, {
                                type: "text",
                                value: e.target.value,
                              })
                            }
                            placeholder="Enter value…"
                            className="h-7 rounded border border-line bg-paper px-2 font-hand text-xs"
                          />
                        )}
                      </div>
                    )
                  })}
                </div>
              )}
            </div>

            {/* Local Snapshots */}
            <div className="flex flex-col gap-2 border-t border-line-soft pt-3">
              <div className="flex items-center justify-between">
                <span className="font-hand font-bold text-ink">Local Snapshots</span>
                <Button
                  size="xs"
                  variant="outline"
                  onClick={async () => {
                    const meta = await createSnapshot(doc.id, `Checkpoint rev ${doc.revision}`)
                    if (meta) setSnapshots((prev) => [meta, ...prev])
                  }}
                >
                  <Icon name="save" size={12} />
                  <span>Save</span>
                </Button>
              </div>
              {snapshots.length > 0 && (
                <div className="flex flex-col gap-1">
                  {snapshots.slice(0, 5).map((snap) => (
                    <div
                      key={snap.id}
                      className="flex items-center justify-between rounded border border-line-soft bg-paper px-2 py-1 text-xs"
                    >
                      <div className="min-w-0">
                        <div className="truncate font-bold">{snap.label ?? `Rev ${snap.revision}`}</div>
                        <div className="text-[10px] text-ink-muted">
                          {formatRelativeDate(snap.createdAt)}
                        </div>
                      </div>
                      <button
                        type="button"
                        onClick={() => void restoreSnapshot(doc.id, snap.id)}
                        className="font-bold text-link hover:underline"
                      >
                        Restore
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        ) : inspectorTab === "outline" ? (
          <div className="flex flex-col gap-2" data-testid="inspector-outline">
            <h3 className="font-hand text-sm font-bold text-ink">Table of Contents</h3>
            {headings.length === 0 ? (
              <p className="py-6 text-center text-xs text-ink-muted">
                Add H1–H6 headings in Page Mode to build a live clickable outline.
              </p>
            ) : (
              <div className="flex flex-col gap-0.5">
                {headings.map((h) => (
                  <button
                    key={h.blockId}
                    type="button"
                    onClick={() => {
                      if (doc.meta.primaryMode !== "page") {
                        void setDocMode(doc.id, "page")
                        setTimeout(() => scrollToBlock(h.blockId), 120)
                      } else {
                        scrollToBlock(h.blockId)
                      }
                    }}
                    style={{ paddingLeft: `${8 + (h.level - 1) * 12}px` }}
                    className="rounded py-1.5 pr-2 text-left font-hand text-sm text-ink-soft transition-colors hover:ll-swipe hover:text-ink"
                  >
                    <span className="mr-1.5 font-mono text-[10px] text-ink-muted">H{h.level}</span>
                    <span className={h.level === 1 ? "font-bold" : undefined}>{h.text}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        ) : inspectorTab === "frames" ? (
          <div className="flex flex-col gap-3" data-testid="inspector-frames">
            <div className="flex items-center justify-between">
              <h3 className="font-hand text-sm font-bold text-ink">
                Edgeless Frames ({frames.length})
              </h3>
              <Button
                size="xs"
                disabled={frames.length === 0}
                onClick={() => {
                  openDoc(doc.id, { mode: "edgeless", focusElementId: frames[0]?.elementId })
                  setTimeout(() => requestPresentation(), 100)
                }}
                data-testid="inspector-start-presentation"
              >
                <Icon name="play" size={12} />
                <span>Start Presentation</span>
              </Button>
            </div>

            {frames.length === 0 ? (
              <p className="py-6 text-center text-xs text-ink-muted">
                Switch to Edgeless Mode and press <kbd>F</kbd> to draw slide frames on the whiteboard.
              </p>
            ) : (
              <div className="flex flex-col gap-2">
                {frames.map((frame, i) => (
                  <button
                    key={frame.elementId}
                    type="button"
                    onClick={() =>
                      openDoc(doc.id, { mode: "edgeless", focusElementId: frame.elementId })
                    }
                    className="flex items-center justify-between gap-2 rounded border border-line-soft bg-paper px-3 py-2 text-left transition-colors hover:ll-swipe"
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      <Badge variant="outline" size="sm">
                        {i + 1}
                      </Badge>
                      <div className="min-w-0">
                        <div className="truncate font-hand text-sm font-bold text-ink">
                          {frame.title}
                        </div>
                        <div className="text-[11px] text-ink-muted">
                          {Math.round(frame.element.xywh.w)} × {Math.round(frame.element.xywh.h)}
                        </div>
                      </div>
                    </div>
                    <Icon name="arrow-up-right" size={14} className="shrink-0 text-ink-muted" />
                  </button>
                ))}
              </div>
            )}
          </div>
        ) : inspectorTab === "links" ? (
          <div className="flex flex-col gap-4" data-testid="inspector-links">
            {/* Incoming Backlinks */}
            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between">
                <h3 className="font-hand text-sm font-bold text-ink">
                  Incoming Backlinks ({backlinks.length})
                </h3>
              </div>
              {backlinks.length === 0 ? (
                <p className="text-xs text-ink-muted">
                  No other documents link here yet. Reference this doc with{" "}
                  <code>[[{doc.meta.title}]]</code>.
                </p>
              ) : (
                <div className="flex flex-col gap-1.5">
                  {backlinks.map((bl, idx) => (
                    <div
                      key={`${bl.sourceDocId}-${idx}`}
                      className="flex flex-col gap-1 rounded border border-line-soft bg-paper p-2.5"
                    >
                      <div className="flex items-center justify-between gap-1">
                        <button
                          type="button"
                          onClick={() => openDoc(bl.sourceDocId)}
                          className="flex min-w-0 items-center gap-1.5 text-left font-hand text-sm font-bold text-link hover:underline"
                        >
                          <DocIcon icon={bl.sourceIcon} fallback="file-text" size={13} />
                          <span className="truncate">{bl.sourceTitle}</span>
                        </button>
                        <button
                          type="button"
                          title="Center Peek"
                          onClick={() => openDoc(bl.sourceDocId, { openIn: "peek" })}
                          className="rounded p-0.5 text-ink-muted hover:text-ink"
                        >
                          <Icon name="eye" size={13} />
                        </button>
                      </div>
                      {bl.snippet && (
                        <p className="line-clamp-2 text-xs text-ink-soft">{bl.snippet}</p>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Outgoing Links */}
            <div className="flex flex-col gap-1.5 border-t border-line-soft pt-3">
              <h3 className="font-hand text-sm font-bold text-ink">
                Outgoing Links ({outgoingLinks.length})
              </h3>
              {outgoingLinks.length === 0 ? (
                <p className="text-xs text-ink-muted">No outgoing document references detected.</p>
              ) : (
                <div className="flex flex-col gap-1.5">
                  {outgoingLinks.map((target) => (
                    <div
                      key={target.id}
                      className="flex items-center justify-between gap-2 rounded border border-line-soft bg-paper px-2.5 py-2"
                    >
                      <button
                        type="button"
                        onClick={() => openDoc(target.id)}
                        className="flex min-w-0 items-center gap-1.5 text-left font-hand text-sm font-bold text-ink hover:text-link"
                      >
                        <DocIcon
                          icon={target.icon}
                          fallback={target.primaryMode === "edgeless" ? "frame" : "file-text"}
                          size={14}
                        />
                        <span className="truncate">{target.title}</span>
                      </button>
                      <button
                        type="button"
                        title="Center Peek"
                        onClick={() => openDoc(target.id, { openIn: "peek" })}
                        className="rounded p-0.5 text-ink-muted hover:text-ink"
                      >
                        <Icon name="eye" size={13} />
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        ) : (
          /* COMMENTS / MARGIN ANNOTATIONS TAB */
          <div className="flex flex-col gap-3" data-testid="inspector-comments">
            <div className="flex items-center justify-between">
              <h3 className="font-hand text-sm font-bold text-ink">
                <Annotate type="underline" color="marker">
                  Margin Notes
                </Annotate>
              </h3>
              <div className="flex gap-1 text-[11px]">
                {(["all", "open", "resolved"] as const).map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => setCommentFilter(f)}
                    className={cn(
                      "rounded px-1.5 py-0.5 font-hand font-bold",
                      commentFilter === f ? "ll-swipe text-ink" : "text-ink-muted",
                    )}
                  >
                    {f.charAt(0).toUpperCase() + f.slice(1)}
                  </button>
                ))}
              </div>
            </div>

            {/* Add Margin Note Form */}
            <div className="flex flex-col gap-1.5 rounded border border-line-soft bg-paper p-2.5">
              <textarea
                rows={2}
                value={commentDraft}
                onChange={(e) => setCommentDraft(e.target.value)}
                placeholder="Jot an offline margin note…"
                className="w-full resize-none bg-transparent font-hand text-sm text-ink outline-none placeholder:text-placeholder"
                data-testid="inspector-comment-input"
              />
              <div className="flex justify-end">
                <Button
                  size="xs"
                  disabled={!commentDraft.trim()}
                  onClick={async () => {
                    const added = await addComment(doc.id, commentDraft)
                    if (added) setCommentDraft("")
                  }}
                  data-testid="inspector-comment-submit"
                >
                  <Icon name="send" size={12} />
                  <span>Pin Note</span>
                </Button>
              </div>
            </div>

            {/* Comment Cards */}
            {filteredComments.length === 0 ? (
              <p className="py-6 text-center text-xs text-ink-muted">
                No margin annotations in this view.
              </p>
            ) : (
              <div className="flex flex-col gap-3">
                {filteredComments.map((comment, idx) => (
                  <StickyNote
                    key={comment.id}
                    color={comment.resolved ? "green" : idx % 2 === 0 ? "yellow" : "blue"}
                    tilt={false}
                    done={comment.resolved}
                    onDoneChange={(done) => void resolveComment(doc.id, comment.id, done)}
                    doneLabel={comment.resolved ? "Reopen note" : "Resolve note"}
                    className="min-h-0 w-full px-3.5 pt-7 pb-3 font-hand text-sm"
                  >
                    {comment.anchorQuote && (
                      <div className="mb-1 border-l-2 border-ink/40 pl-2 text-xs italic text-ink-soft">
                        &ldquo;{comment.anchorQuote}&rdquo;
                      </div>
                    )}
                    <StickyNoteContent className="text-sm leading-snug text-ink">
                      {comment.body}
                    </StickyNoteContent>

                    {/* Replies */}
                    {comment.replies.length > 0 && (
                      <div className="mt-2 flex flex-col gap-1 border-t border-ink/15 pt-1.5">
                        {comment.replies.map((r) => (
                          <div key={r.id} className="text-xs text-ink-soft">
                            <strong className="text-ink">{r.author}:</strong> {r.body}
                          </div>
                        ))}
                      </div>
                    )}

                    {replyTargetId === comment.id && (
                      <div className="mt-2 flex items-center gap-1">
                        <input
                          type="text"
                          value={replyDraft}
                          onChange={(e) => setReplyDraft(e.target.value)}
                          placeholder="Reply…"
                          autoFocus
                          onKeyDown={(e) => {
                            if (e.key === "Enter" && replyDraft.trim()) {
                              void replyComment(doc.id, comment.id, replyDraft).then(() => {
                                setReplyDraft("")
                                setReplyTargetId(null)
                              })
                            }
                          }}
                          className="h-6 min-w-0 flex-1 rounded border border-ink/30 bg-paper/90 px-1.5 text-xs"
                        />
                        <button
                          type="button"
                          onClick={() => {
                            if (!replyDraft.trim()) return
                            void replyComment(doc.id, comment.id, replyDraft).then(() => {
                              setReplyDraft("")
                              setReplyTargetId(null)
                            })
                          }}
                          className="rounded bg-ink px-1.5 py-0.5 text-[11px] font-bold text-paper"
                        >
                          Send
                        </button>
                      </div>
                    )}

                    <StickyNoteFooter className="flex items-center justify-between pt-2 text-xs">
                      <span>
                        {comment.author} • {formatRelativeDate(comment.createdAt)}
                      </span>
                      <div className="flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() =>
                            setReplyTargetId((curr) => (curr === comment.id ? null : comment.id))
                          }
                          className="font-bold text-ink-you hover:underline"
                        >
                          Reply
                        </button>
                        <button
                          type="button"
                          onClick={() => void deleteComment(doc.id, comment.id)}
                          className="text-ink-muted hover:text-destructive"
                          aria-label="Delete comment"
                        >
                          <Icon name="trash" size={12} />
                        </button>
                      </div>
                    </StickyNoteFooter>
                  </StickyNote>
                ))}
              </div>
            )}
          </div>
        )}
      </div>
    </aside>
  )
}
