import * as React from "react"
import { getBlobUrl, rpcExpect, uploadBlob } from "@/api/client"
import type {
  CustomPropertyDef,
  CustomPropertyValue,
  Doc,
  DocMeta,
  DocMode,
  DocSummary,
  Tag,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Sticker } from "@/components/ui/sticker"
import { cn } from "@/lib/utils"
import {
  DocIconView,
  PICKER_EMOJIS,
  PICKER_ICON_NAMES,
  PICKER_STICKER_NAMES,
  resolveSafeIconName,
} from "./icon-utils"

const COVER_PRESETS = [
  {
    id: "preset:desk-sage",
    label: "Studio Desk Sage",
    style:
      "background: linear-gradient(125deg, #a8c8bb 0%, #c8ded3 55%, #dfe9d8 100%);",
  },
  {
    id: "preset:kraft-warm",
    label: "Warm Kraft",
    style:
      "background: linear-gradient(135deg, #dcc8a3 0%, #ebd9b7 52%, #f8f2de 100%);",
  },
  {
    id: "preset:blueprint-blue",
    label: "Blueprint Grid",
    style:
      "background: linear-gradient(135deg, #2c4f9e 0%, #4b73bd 60%, #8fb0d4 100%);",
  },
  {
    id: "preset:sunset-marker",
    label: "Marker Sunset",
    style:
      "background: linear-gradient(125deg, #df6b3c 0%, #f59a2f 52%, #f7e38a 100%);",
  },
  {
    id: "preset:botanical-olive",
    label: "Botanical",
    style:
      "background: linear-gradient(125deg, #3b7a4b 0%, #6f9e6b 55%, #cfe6a8 100%);",
  },
  {
    id: "preset:chalk-slate",
    label: "Chalkboard",
    style:
      "background: linear-gradient(125deg, #2a2420 0%, #3d3630 55%, #5a554e 100%);",
  },
] as const

const TAG_PALETTE = [
  "#df6b3c",
  "#2c4f9e",
  "#3b7a4b",
  "#8f6fd6",
  "#c58b2b",
  "#c2412d",
  "#2fb1a3",
] as const

export interface DocHeaderProps {
  workspaceId: string
  doc: Doc
  allDocs: DocSummary[]
  tags: Tag[]
  customPropertyDefs: CustomPropertyDef[]
  displayDocInfo: boolean
  isEmptyDoc: boolean
  onUpdateMeta: (patch: Partial<DocMeta>) => Promise<void>
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
  onFocusFirstBlock: () => void
  onApplyTemplate: (templateDocId: string) => Promise<void>
}

export const DocHeader = React.memo(function DocHeader({
  workspaceId,
  doc,
  allDocs,
  tags,
  customPropertyDefs,
  displayDocInfo,
  isEmptyDoc,
  onUpdateMeta,
  onOpenDoc,
  onFocusFirstBlock,
  onApplyTemplate,
}: DocHeaderProps) {
  const [titleValue, setTitleValue] = React.useState(doc.meta.title)
  const titleComposingRef = React.useRef(false)
  const titleSaveTimerRef = React.useRef<number | undefined>(undefined)
  const titleTextareaRef = React.useRef<HTMLTextAreaElement | null>(null)

  const [iconPickerOpen, setIconPickerOpen] = React.useState(false)
  const [iconTab, setIconTab] = React.useState<"icons" | "stickers" | "emoji">("icons")
  const [coverPickerOpen, setCoverPickerOpen] = React.useState(false)
  const [uploadingCover, setUploadingCover] = React.useState(false)
  const [infoExpanded, setInfoExpanded] = React.useState(true)

  const [tagPopoverOpen, setTagPopoverOpen] = React.useState(false)
  const [newTagName, setNewTagName] = React.useState("")
  const [localTags, setLocalTags] = React.useState<Tag[]>(tags)
  const [templatePopoverOpen, setTemplatePopoverOpen] = React.useState(false)

  const coverFileInputRef = React.useRef<HTMLInputElement | null>(null)

  const lastTitleWidthRef = React.useRef<number>(0)

  const syncTitleHeight = React.useCallback(() => {
    const el = titleTextareaRef.current
    if (!el) return
    const prev = el.style.height
    el.style.height = "auto"
    const next = `${el.scrollHeight}px`
    el.style.height = next !== prev ? next : prev
  }, [])

  React.useLayoutEffect(() => {
    syncTitleHeight()
  }, [titleValue, syncTitleHeight])

  React.useEffect(() => {
    const el = titleTextareaRef.current
    if (!el) return
    lastTitleWidthRef.current = el.clientWidth
    const ro = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width ?? el.clientWidth
      if (Math.abs(width - lastTitleWidthRef.current) > 0.5) {
        lastTitleWidthRef.current = width
        syncTitleHeight()
      }
    })
    ro.observe(el)
    if (document.fonts && document.fonts.ready) {
      void document.fonts.ready.then(syncTitleHeight)
    }
    return () => ro.disconnect()
  }, [syncTitleHeight])

  React.useEffect(() => {
    setLocalTags(tags)
  }, [tags])

  React.useEffect(() => {
    if (!titleComposingRef.current) {
      setTitleValue(doc.meta.title)
    }
  }, [doc.id, doc.meta.title])

  React.useEffect(
    () => () => {
      window.clearTimeout(titleSaveTimerRef.current)
    },
    [],
  )

  const scheduleTitlePersist = React.useCallback(
    (nextTitle: string, immediate = false) => {
      window.clearTimeout(titleSaveTimerRef.current)
      if (immediate) {
        if (nextTitle !== doc.meta.title) {
          void onUpdateMeta({ title: nextTitle })
        }
        return
      }
      titleSaveTimerRef.current = window.setTimeout(() => {
        if (nextTitle !== doc.meta.title) {
          void onUpdateMeta({ title: nextTitle })
        }
      }, 350)
    },
    [doc.meta.title, onUpdateMeta],
  )

  const coverValue = doc.meta.coverBlobHash
  const matchedPreset = coverValue?.startsWith("preset:")
    ? COVER_PRESETS.find((p) => p.id === coverValue)
    : undefined

  const handleUploadCover = async (file: File) => {
    setUploadingCover(true)
    try {
      const meta = await uploadBlob(workspaceId, file)
      await onUpdateMeta({ coverBlobHash: meta.hash })
      setCoverPickerOpen(false)
    } finally {
      setUploadingCover(false)
    }
  }

  const handleToggleTag = async (tagId: string) => {
    const exists = doc.meta.tags.includes(tagId)
    const nextTags = exists
      ? doc.meta.tags.filter((t) => t !== tagId)
      : [...doc.meta.tags, tagId]
    await onUpdateMeta({ tags: nextTags })
  }

  const handleCreateTag = async (e: React.FormEvent) => {
    e.preventDefault()
    const trimmed = newTagName.trim()
    if (!trimmed) return
    const id = trimmed.toLowerCase().replace(/\s+/g, "-")
    const existing = localTags.find(
      (t) => t.id === id || t.name.toLowerCase() === trimmed.toLowerCase(),
    )
    if (existing) {
      if (!doc.meta.tags.includes(existing.id)) {
        await onUpdateMeta({ tags: [...doc.meta.tags, existing.id] })
      }
      setNewTagName("")
      return
    }
    const color = TAG_PALETTE[localTags.length % TAG_PALETTE.length]
    const now = new Date().toISOString()
    const tag: Tag = {
      id,
      workspaceId,
      name: trimmed,
      color,
      createdAt: now,
    }
    try {
      const res = await rpcExpect({ op: "upsertTag", params: { workspaceId, tag } }, "tag")
      setLocalTags((prev) => [...prev, res.value])
      await onUpdateMeta({ tags: [...doc.meta.tags, res.value.id] })
      setNewTagName("")
    } catch {
      // Fallback: still attach string tag id on doc meta
      await onUpdateMeta({ tags: [...doc.meta.tags, id] })
      setNewTagName("")
    }
  }

  const handlePropertyChange = async (propId: string, value: CustomPropertyValue) => {
    const nextProps = {
      ...doc.meta.properties,
      [propId]: value,
    }
    await onUpdateMeta({ properties: nextProps })
  }

  const sortedDefs = React.useMemo(
    () => [...customPropertyDefs].sort((a, b) => a.order - b.order),
    [customPropertyDefs],
  )

  const templateDocs = React.useMemo(
    () => allDocs.filter((d) => d.isTemplate && !d.trashed && d.id !== doc.id),
    [allDocs, doc.id],
  )

  return (
    <header className="mb-6">
      {/* Optional Cover Banner */}
      {coverValue ? (
        <div
          data-testid="doc-cover-banner"
          className="group/cover relative -mx-6 -mt-6 mb-6 h-36 overflow-hidden border-b border-line-soft sm:-mx-10 sm:-mt-8 sm:h-44"
        >
          {matchedPreset ? (
            <div
              className="size-full"
              style={{
                background: matchedPreset.style.replace(/^background:\s*/, "").replace(/;$/, ""),
              }}
            />
          ) : (
            <img
              src={getBlobUrl(coverValue, workspaceId)}
              alt="Document cover"
              className="size-full object-cover"
            />
          )}
          <div className="absolute inset-0 bg-gradient-to-t from-ink/20 to-transparent opacity-0 transition-opacity group-hover/cover:opacity-100" />
          <div className="absolute end-3 bottom-3 flex items-center gap-1.5 opacity-90 sm:opacity-0 sm:group-hover/cover:opacity-100">
            <Popover open={coverPickerOpen} onOpenChange={setCoverPickerOpen}>
              <PopoverTrigger asChild>
                <Button type="button" size="xs" variant="secondary">
                  <Icon name="image" size={13} />
                  Change cover
                </Button>
              </PopoverTrigger>
              <PopoverContent align="end" className="w-72 p-3">
                <CoverPickerBody
                  uploading={uploadingCover}
                  onPickPreset={async (presetId) => {
                    await onUpdateMeta({ coverBlobHash: presetId })
                    setCoverPickerOpen(false)
                  }}
                  onTriggerUpload={() => coverFileInputRef.current?.click()}
                />
              </PopoverContent>
            </Popover>
            <Button
              type="button"
              size="xs"
              variant="secondary"
              onClick={() => void onUpdateMeta({ coverBlobHash: null })}
            >
              <Icon name="trash" size={13} />
              Remove
            </Button>
          </div>
        </div>
      ) : null}

      <input
        ref={coverFileInputRef}
        type="file"
        accept="image/*"
        className="hidden"
        onChange={(e) => {
          const f = e.target.files?.[0]
          if (f) void handleUploadCover(f)
          e.target.value = ""
        }}
      />

      {/* Quick Hover Actions Row (Add Icon / Add Cover) */}
      <div className="mb-2 flex flex-wrap items-center gap-2 text-xs text-ink-muted">
        {!doc.meta.icon && (
          <Popover open={iconPickerOpen} onOpenChange={setIconPickerOpen}>
            <PopoverTrigger asChild>
              <button
                type="button"
                data-testid="add-icon-btn"
                className="inline-flex items-center gap-1 rounded-xs px-1.5 py-0.5 hover:bg-hi/35 hover:text-ink"
              >
                <Icon name="sparkles" size={13} />
                Add icon
              </button>
            </PopoverTrigger>
            <PopoverContent align="start" className="w-80 p-3">
              <IconPickerBody
                tab={iconTab}
                onTabChange={setIconTab}
                onSelect={async (val) => {
                  await onUpdateMeta({ icon: val })
                  setIconPickerOpen(false)
                }}
              />
            </PopoverContent>
          </Popover>
        )}

        {!coverValue && (
          <Popover open={coverPickerOpen} onOpenChange={setCoverPickerOpen}>
            <PopoverTrigger asChild>
              <button
                type="button"
                data-testid="add-cover-btn"
                className="inline-flex items-center gap-1 rounded-xs px-1.5 py-0.5 hover:bg-hi/35 hover:text-ink"
              >
                <Icon name="image" size={13} />
                Add cover
              </button>
            </PopoverTrigger>
            <PopoverContent align="start" className="w-72 p-3">
              <CoverPickerBody
                uploading={uploadingCover}
                onPickPreset={async (presetId) => {
                  await onUpdateMeta({ coverBlobHash: presetId })
                  setCoverPickerOpen(false)
                }}
                onTriggerUpload={() => coverFileInputRef.current?.click()}
              />
            </PopoverContent>
          </Popover>
        )}

        {doc.meta.isTemplate && (
          <Badge variant="secondary" size="sm" data-testid="template-badge">
            <Icon name="sparkles" size={12} />
            Template
          </Badge>
        )}

        {doc.meta.isJournal && doc.meta.journalDate && (
          <Badge variant="outline" size="sm" data-testid="journal-badge">
            <Icon name="calendar" size={12} />
            Journal · {doc.meta.journalDate}
          </Badge>
        )}
      </div>

      {/* Page Icon + Editable Title */}
      <div className="flex items-start gap-3">
        {doc.meta.icon ? (
          <Popover open={iconPickerOpen} onOpenChange={setIconPickerOpen}>
            <PopoverTrigger asChild>
              <button
                type="button"
                data-testid="doc-icon-trigger"
                title="Change page icon"
                className="mt-1 flex size-11 shrink-0 items-center justify-center rounded-sm border border-transparent text-ink transition-colors hover:border-pencil-mark/60 hover:bg-hi/30"
              >
                <DocIconView icon={doc.meta.icon} size={32} />
              </button>
            </PopoverTrigger>
            <PopoverContent align="start" className="w-80 p-3">
              <IconPickerBody
                tab={iconTab}
                onTabChange={setIconTab}
                hasExisting
                onSelect={async (val) => {
                  await onUpdateMeta({ icon: val })
                  setIconPickerOpen(false)
                }}
              />
            </PopoverContent>
          </Popover>
        ) : null}

        <textarea
          ref={titleTextareaRef}
          rows={1}
          value={titleValue}
          data-testid="doc-title-input"
          aria-label="Document title"
          placeholder="Untitled page..."
          onCompositionStart={() => {
            titleComposingRef.current = true
          }}
          onCompositionEnd={(e) => {
            titleComposingRef.current = false
            const val = e.currentTarget.value.replace(/\r?\n/g, " ")
            setTitleValue(val)
            scheduleTitlePersist(val, true)
          }}
          onChange={(e) => {
            const val = e.target.value.replace(/\r?\n/g, " ")
            setTitleValue(val)
            if (!titleComposingRef.current) {
              scheduleTitlePersist(val, false)
            }
          }}
          onBlur={() => {
            if (!titleComposingRef.current) {
              scheduleTitlePersist(titleValue, true)
            }
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !titleComposingRef.current && !e.nativeEvent.isComposing) {
              e.preventDefault()
              scheduleTitlePersist(titleValue, true)
              onFocusFirstBlock()
            }
          }}
          className="block w-full min-w-0 resize-none overflow-hidden bg-transparent font-script text-[1.75rem] leading-tight font-bold break-words text-ink placeholder:text-pencil-text/50 focus:outline-none sm:text-[2.6rem]"
        />
      </div>

      {/* Collapsible Doc Info Strip (Tags + Custom Properties) */}
      {displayDocInfo && (
        <div
          data-testid="doc-info-strip"
          className="mt-4 rounded-xs border border-line-soft/80 bg-paper-shade/25 px-3 py-2"
        >
          <button
            type="button"
            onClick={() => setInfoExpanded((v) => !v)}
            className="flex w-full items-center justify-between text-xs font-type tracking-wide text-ink-muted hover:text-ink"
          >
            <span className="flex items-center gap-1.5">
              <Icon name={infoExpanded ? "chevron-down" : "chevron-right"} size={13} />
              Document Info
              {doc.meta.tags.length > 0 ? ` · ${doc.meta.tags.length} tag${doc.meta.tags.length === 1 ? "" : "s"}` : ""}
            </span>
            <span className="font-mono text-[11px]">
              Updated {new Date(doc.meta.updatedAt).toLocaleDateString()}
            </span>
          </button>

          {infoExpanded && (
            <div className="mt-2.5 flex flex-col gap-2 border-t border-line-soft/60 pt-2.5 text-sm">
              {/* Tags Row */}
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="flex w-28 shrink-0 items-center gap-1.5 text-xs font-type text-ink-muted">
                  <Icon name="tag" size={13} />
                  Tags
                </span>
                <div className="flex flex-1 flex-wrap items-center gap-1.5">
                  {doc.meta.tags.map((tagId) => {
                    const tagObj = localTags.find((t) => t.id === tagId)
                    const label = tagObj?.name ?? tagId
                    const color = tagObj?.color ?? "#df6b3c"
                    return (
                      <span
                        key={tagId}
                        data-testid={`doc-tag-${tagId}`}
                        className="inline-flex items-center gap-1 rounded-xs border border-pencil-mark/50 bg-slip px-2 py-0.5 text-xs font-hand font-bold text-ink"
                      >
                        <span
                          className="size-2 rounded-full"
                          style={{ backgroundColor: color }}
                        />
                        {label}
                        <button
                          type="button"
                          aria-label={`Remove tag ${label}`}
                          onClick={() => void handleToggleTag(tagId)}
                          className="ms-0.5 text-ink-muted hover:text-red"
                        >
                          <Icon name="x" size={11} />
                        </button>
                      </span>
                    )
                  })}

                  <Popover open={tagPopoverOpen} onOpenChange={setTagPopoverOpen}>
                    <PopoverTrigger asChild>
                      <button
                        type="button"
                        data-testid="add-tag-btn"
                        className="inline-flex items-center gap-1 rounded-xs border border-dashed border-pencil-mark/70 px-2 py-0.5 text-xs text-ink-muted hover:border-ink hover:bg-hi/30 hover:text-ink"
                      >
                        <Icon name="plus" size={11} />
                        Add tag
                      </button>
                    </PopoverTrigger>
                    <PopoverContent align="start" className="w-60 p-2.5">
                      <div className="flex flex-col gap-2">
                        <form onSubmit={handleCreateTag} className="flex gap-1">
                          <input
                            type="text"
                            value={newTagName}
                            onChange={(e) => setNewTagName(e.target.value)}
                            placeholder="New or filter tag..."
                            className="h-7 flex-1 rounded-xs border border-pencil-mark bg-paper px-2 font-hand text-xs text-ink outline-none focus:border-focus"
                          />
                          <Button type="submit" size="xs">
                            Add
                          </Button>
                        </form>
                        <div className="flex max-h-40 flex-col gap-0.5 overflow-y-auto">
                          {localTags.map((t) => {
                            const selected = doc.meta.tags.includes(t.id)
                            return (
                              <button
                                key={t.id}
                                type="button"
                                onClick={() => void handleToggleTag(t.id)}
                                className={cn(
                                  "flex items-center gap-2 rounded-xs px-2 py-1 text-start text-xs hover:bg-hi/40",
                                  selected && "bg-hi/55 font-bold",
                                )}
                              >
                                <span
                                  className="size-2.5 shrink-0 rounded-full"
                                  style={{ backgroundColor: t.color }}
                                />
                                <span className="flex-1 truncate">{t.name}</span>
                                {selected ? <Icon name="check" size={12} /> : null}
                              </button>
                            )
                          })}
                        </div>
                      </div>
                    </PopoverContent>
                  </Popover>
                </div>
              </div>

              {/* Custom Properties Inline Editors */}
              {sortedDefs.map((def) => {
                const current = doc.meta.properties[def.id]
                return (
                  <div key={def.id} className="flex flex-wrap items-center gap-1.5">
                    <span className="flex w-28 shrink-0 items-center gap-1.5 text-xs font-type text-ink-muted">
                      <Icon
                        name={resolveSafeIconName(def.icon, "tag")}
                        size={13}
                      />
                      <span className="truncate">{def.name}</span>
                    </span>
                    <div className="flex-1">
                      <CustomPropertyEditor
                        def={def}
                        value={current}
                        onChange={(val) => void handlePropertyChange(def.id, val)}
                      />
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </div>
      )}

      {/* Empty New Doc Quick-Start Strip (AFFiNE blank doc UX) */}
      {isEmptyDoc && (
        <Paper
          stock="card"
          tilt={false}
          data-testid="empty-doc-quickstart"
          className="mt-5 flex flex-wrap items-center gap-2 border border-pencil-mark/50 px-3.5 py-2.5"
        >
          <span className="me-1 text-xs font-type text-ink-muted">Start with:</span>
          <Button type="button" size="xs" variant="outline" onClick={onFocusFirstBlock}>
            <Icon name="file-text" size={13} />
            Blank Page
          </Button>
          <Button
            type="button"
            size="xs"
            variant="outline"
            onClick={() => onOpenDoc(doc.id, { mode: "edgeless" })}
          >
            <Icon name="frame" size={13} />
            Switch to Edgeless
          </Button>

          <Popover open={templatePopoverOpen} onOpenChange={setTemplatePopoverOpen}>
            <PopoverTrigger asChild>
              <Button type="button" size="xs" variant="secondary">
                <Icon name="book-open" size={13} />
                Pick a Template
              </Button>
            </PopoverTrigger>
            <PopoverContent align="start" className="w-64 p-2">
              {templateDocs.length === 0 ? (
                <div className="p-2 text-xs text-ink-muted">
                  No templates yet. Save any doc as a template to reuse it here.
                </div>
              ) : (
                <div className="flex flex-col gap-1">
                  {templateDocs.map((tpl) => (
                    <button
                      key={tpl.id}
                      type="button"
                      onClick={async () => {
                        await onApplyTemplate(tpl.id)
                        setTemplatePopoverOpen(false)
                      }}
                      className="flex items-center gap-2 rounded-xs px-2 py-1.5 text-start text-sm hover:bg-hi/45"
                    >
                      <DocIconView icon={tpl.icon} size={15} />
                      <span className="truncate font-bold">{tpl.title}</span>
                    </button>
                  ))}
                </div>
              )}
            </PopoverContent>
          </Popover>
        </Paper>
      )}
    </header>
  )
}, (prev, next) => {
  return (
    prev.workspaceId === next.workspaceId &&
    prev.doc.id === next.doc.id &&
    prev.doc.meta.title === next.doc.meta.title &&
    prev.doc.meta.icon === next.doc.meta.icon &&
    prev.doc.meta.coverBlobHash === next.doc.meta.coverBlobHash &&
    prev.doc.meta.tags === next.doc.meta.tags &&
    prev.doc.meta.properties === next.doc.meta.properties &&
    prev.doc.meta.isTemplate === next.doc.meta.isTemplate &&
    prev.doc.meta.isJournal === next.doc.meta.isJournal &&
    prev.doc.meta.journalDate === next.doc.meta.journalDate &&
    prev.doc.rootBlockIds.length === next.doc.rootBlockIds.length &&
    prev.tags === next.tags &&
    prev.customPropertyDefs === next.customPropertyDefs &&
    prev.displayDocInfo === next.displayDocInfo &&
    prev.isEmptyDoc === next.isEmptyDoc &&
    prev.allDocs === next.allDocs
  )
})

function CustomPropertyEditor({
  def,
  value,
  onChange,
}: {
  def: CustomPropertyDef
  value: CustomPropertyValue | undefined
  onChange: (val: CustomPropertyValue) => void
}) {
  if (def.propertyType === "checkbox") {
    const checked = value?.type === "checkbox" ? value.value : false
    return (
      <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-ink">
        <Checkbox
          checked={checked}
          onCheckedChange={(v) => onChange({ type: "checkbox", value: v === true })}
        />
        <span>{checked ? "Yes" : "No"}</span>
      </label>
    )
  }

  if (def.propertyType === "number") {
    const num = value?.type === "number" ? String(value.value) : ""
    return (
      <input
        type="number"
        defaultValue={num}
        key={`${def.id}-${num}`}
        placeholder="0"
        onBlur={(e) => {
          const parsed = Number(e.target.value)
          if (!Number.isNaN(parsed)) {
            onChange({ type: "number", value: parsed })
          }
        }}
        className="h-6 w-32 rounded-xs border border-transparent bg-transparent px-1.5 font-mono text-xs text-ink hover:border-pencil-mark/50 focus:border-focus focus:bg-paper focus:outline-none"
      />
    )
  }

  if (def.propertyType === "date") {
    const dateVal = value?.type === "date" ? value.value : ""
    return (
      <input
        type="date"
        value={dateVal}
        onChange={(e) => onChange({ type: "date", value: e.target.value })}
        className="h-6 rounded-xs border border-transparent bg-transparent px-1.5 font-mono text-xs text-ink hover:border-pencil-mark/50 focus:border-focus focus:bg-paper focus:outline-none"
      />
    )
  }

  if (def.propertyType === "tags") {
    const joined = value?.type === "tags" ? value.value.join(", ") : ""
    return (
      <input
        type="text"
        defaultValue={joined}
        key={`${def.id}-${joined}`}
        placeholder="Comma-separated values..."
        onBlur={(e) => {
          const arr = e.target.value
            .split(",")
            .map((s) => s.trim())
            .filter(Boolean)
          onChange({ type: "tags", value: arr })
        }}
        className="h-6 w-full max-w-xs rounded-xs border border-transparent bg-transparent px-1.5 font-hand text-xs text-ink hover:border-pencil-mark/50 focus:border-focus focus:bg-paper focus:outline-none"
      />
    )
  }

  // Default: text
  const strVal = value?.type === "text" ? value.value : ""
  return (
    <input
      type="text"
      defaultValue={strVal}
      key={`${def.id}-${strVal}`}
      placeholder="Empty"
      onBlur={(e) => {
        if (e.target.value !== strVal) {
          onChange({ type: "text", value: e.target.value })
        }
      }}
      className="h-6 w-full max-w-xs rounded-xs border border-transparent bg-transparent px-1.5 font-hand text-xs text-ink hover:border-pencil-mark/50 focus:border-focus focus:bg-paper focus:outline-none"
    />
  )
}

function CoverPickerBody({
  uploading,
  onPickPreset,
  onTriggerUpload,
}: {
  uploading: boolean
  onPickPreset: (presetId: string) => Promise<void>
  onTriggerUpload: () => void
}) {
  return (
    <div className="flex flex-col gap-2.5">
      <div className="text-xs font-type text-ink-muted">Looseleaf Paper &amp; Wash Covers</div>
      <div className="grid grid-cols-3 gap-1.5">
        {COVER_PRESETS.map((p) => (
          <button
            key={p.id}
            type="button"
            title={p.label}
            onClick={() => void onPickPreset(p.id)}
            className="h-10 rounded-xs border border-pencil-mark/60 transition-transform hover:scale-105"
            style={{
              background: p.style.replace(/^background:\s*/, "").replace(/;$/, ""),
            }}
          />
        ))}
      </div>
      <Button
        type="button"
        size="xs"
        variant="outline"
        disabled={uploading}
        onClick={onTriggerUpload}
        className="w-full"
      >
        <Icon name="upload" size={13} />
        {uploading ? "Uploading..." : "Upload Local Cover Image"}
      </Button>
    </div>
  )
}

function IconPickerBody({
  tab,
  onTabChange,
  hasExisting = false,
  onSelect,
}: {
  tab: "icons" | "stickers" | "emoji"
  onTabChange: (t: "icons" | "stickers" | "emoji") => void
  hasExisting?: boolean
  onSelect: (val: string | null) => Promise<void>
}) {
  return (
    <div className="flex flex-col gap-2.5">
      <div className="flex items-center justify-between border-b border-line-soft pb-1.5">
        <div className="flex items-center gap-1">
          {(["icons", "stickers", "emoji"] as const).map((t) => (
            <button
              key={t}
              type="button"
              onClick={() => onTabChange(t)}
              className={cn(
                "rounded-xs px-2 py-0.5 text-xs font-hand font-bold capitalize",
                tab === t ? "bg-hi/65 text-ink" : "text-ink-muted hover:bg-hi/25",
              )}
            >
              {t}
            </button>
          ))}
        </div>
        {hasExisting && (
          <button
            type="button"
            onClick={() => void onSelect(null)}
            className="text-xs text-red hover:underline"
          >
            Remove
          </button>
        )}
      </div>

      {tab === "icons" && (
        <div className="grid max-h-52 grid-cols-6 gap-1 overflow-y-auto">
          {PICKER_ICON_NAMES.map((name) => (
            <button
              key={name}
              type="button"
              title={name}
              onClick={() => void onSelect(name)}
              className="flex size-9 items-center justify-center rounded-xs text-ink hover:bg-hi/50"
            >
              <Icon name={name} size={18} />
            </button>
          ))}
        </div>
      )}

      {tab === "stickers" && (
        <div className="grid max-h-52 grid-cols-4 gap-1.5 overflow-y-auto">
          {PICKER_STICKER_NAMES.map((name) => (
            <button
              key={name}
              type="button"
              title={name}
              onClick={() => void onSelect(`sticker:${name}`)}
              className="flex h-12 items-center justify-center rounded-xs hover:bg-hi/40"
            >
              <Sticker name={name} size={36} rotate={0} shadow={false} />
            </button>
          ))}
        </div>
      )}

      {tab === "emoji" && (
        <div className="grid max-h-52 grid-cols-8 gap-1 overflow-y-auto">
          {PICKER_EMOJIS.map((em) => (
            <button
              key={em}
              type="button"
              onClick={() => void onSelect(em)}
              className="flex size-8 items-center justify-center rounded-xs text-lg hover:bg-hi/45"
            >
              {em}
            </button>
          ))}
        </div>
      )}
    </div>
  )
}
