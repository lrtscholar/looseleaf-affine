import * as React from "react"
import { toast } from "sonner"

import type {
  CollectionRule,
  DocMode,
  DocSummary,
  GroupByParams,
  OrderByParams,
  RuleField,
  SortDirection,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Icon } from "@/components/ui/icon"
import { IndexCard, IndexCardContent, IndexCardFooter, IndexCardHeader, IndexCardTitle } from "@/components/ui/index-card"
import { Input } from "@/components/ui/input"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { DocIcon, formatRelativeDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

type DisplayMode = "table" | "grid"
type GroupKey = "none" | "mode" | "folder" | "favorite" | "tag"
type SortKey = "updatedAt" | "createdAt" | "title"

export function AllDocsView({
  initialFilterTagId,
  initialFolderId,
}: {
  initialFilterTagId?: string | null
  initialFolderId?: string | null
}): React.JSX.Element {
  const {
    activeWorkspace,
    docs,
    tags,
    folders,
    docBundles,
    openDoc,
    createDoc,
    toggleFavorite,
    trashDoc,
    duplicateDoc,
    moveDocToFolder,
    saveFiltersAsCollection,
  } = useWorkspace()

  const [display, setDisplay] = React.useState<DisplayMode>("table")
  const [searchText, setSearchText] = React.useState("")
  const [modeFilter, setModeFilter] = React.useState<DocMode | "all">("all")
  const [tagFilter, setTagFilter] = React.useState<string>(initialFilterTagId ?? "all")
  const [folderFilter, setFolderFilter] = React.useState<string>(initialFolderId ?? "all")
  const [onlyFavorites, setOnlyFavorites] = React.useState(false)
  const [templateFilter, setTemplateFilter] = React.useState<"hide" | "only" | "all">("hide")
  const [customPropFilterId, setCustomPropFilterId] = React.useState<string>("none")
  const [customPropFilterText, setCustomPropFilterText] = React.useState<string>("")
  const [groupBy, setGroupBy] = React.useState<GroupKey>("none")
  const [sortBy, setSortBy] = React.useState<SortKey>("updatedAt")
  const [sortDir, setSortDir] = React.useState<SortDirection>("desc")

  const [selectedIds, setSelectedIds] = React.useState<Set<string>>(new Set())
  const [saveColOpen, setSaveColOpen] = React.useState(false)
  const [newColName, setNewColName] = React.useState("")

  React.useEffect(() => {
    if (initialFilterTagId) setTagFilter(initialFilterTagId)
  }, [initialFilterTagId])

  React.useEffect(() => {
    if (initialFolderId) setFolderFilter(initialFolderId)
  }, [initialFolderId])

  const customDefs = activeWorkspace?.customProperties ?? []

  const filteredDocs = React.useMemo(() => {
    const q = searchText.trim().toLowerCase()
    const list = docs.filter((d) => {
      if (templateFilter === "hide" && d.isTemplate) return false
      if (templateFilter === "only" && !d.isTemplate) return false
      if (modeFilter !== "all" && d.primaryMode !== modeFilter) return false
      if (onlyFavorites && !d.favorite) return false
      if (tagFilter !== "all" && !d.tags.includes(tagFilter)) return false
      if (folderFilter !== "all") {
        if (folderFilter === "__root__" && d.folderId !== null) return false
        if (folderFilter !== "__root__" && d.folderId !== folderFilter) return false
      }
      if (q) {
        const hay = `${d.title} ${d.excerpt} ${d.tags.join(" ")}`.toLowerCase()
        if (!hay.includes(q)) return false
      }
      if (customPropFilterId !== "none" && customPropFilterText.trim()) {
        const bundle = docBundles[d.id]
        const propVal = bundle?.doc.meta.properties[customPropFilterId]
        const needle = customPropFilterText.trim().toLowerCase()
        if (!propVal) return false
        const serialized =
          propVal.type === "tags"
            ? propVal.value.join(" ")
            : String(propVal.value)
        if (!serialized.toLowerCase().includes(needle)) return false
      }
      return true
    })

    const sorted = list.slice().sort((a, b) => {
      let cmp = 0
      if (sortBy === "title") {
        cmp = a.title.localeCompare(b.title)
      } else if (sortBy === "createdAt") {
        cmp = new Date(a.createdAt).getTime() - new Date(b.createdAt).getTime()
      } else {
        cmp = new Date(a.updatedAt).getTime() - new Date(b.updatedAt).getTime()
      }
      return sortDir === "asc" ? cmp : -cmp
    })

    return sorted
  }, [
    docs,
    templateFilter,
    modeFilter,
    onlyFavorites,
    tagFilter,
    folderFilter,
    searchText,
    customPropFilterId,
    customPropFilterText,
    docBundles,
    sortBy,
    sortDir,
  ])

  const groupedDocs = React.useMemo<Array<{ key: string; label: string; docs: DocSummary[] }>>(() => {
    if (groupBy === "none") {
      return [{ key: "all", label: "All Documents", docs: filteredDocs }]
    }
    const map = new Map<string, { label: string; docs: DocSummary[] }>()
    const folderMap = new Map(folders.map((f) => [f.id, f.name]))

    const add = (key: string, label: string, doc: DocSummary) => {
      const bucket = map.get(key)
      if (bucket) bucket.docs.push(doc)
      else map.set(key, { label, docs: [doc] })
    }

    for (const doc of filteredDocs) {
      if (groupBy === "mode") {
        add(doc.primaryMode, doc.primaryMode === "edgeless" ? "Edgeless Whiteboards" : "Page Documents", doc)
      } else if (groupBy === "favorite") {
        add(doc.favorite ? "fav" : "normal", doc.favorite ? "Favorites" : "Other Docs", doc)
      } else if (groupBy === "folder") {
        const key = doc.folderId ?? "__root__"
        const label = doc.folderId ? (folderMap.get(doc.folderId) ?? "Folder") : "Unfiled (Root)"
        add(key, label, doc)
      } else if (groupBy === "tag") {
        if (doc.tags.length === 0) {
          add("__untagged__", "Untagged", doc)
        } else {
          for (const t of doc.tags) {
            add(t, `#${t}`, doc)
          }
        }
      }
    }

    return Array.from(map.entries()).map(([key, v]) => ({ key, label: v.label, docs: v.docs }))
  }, [filteredDocs, folders, groupBy])

  const hasActiveFilters =
    searchText.trim().length > 0 ||
    modeFilter !== "all" ||
    tagFilter !== "all" ||
    folderFilter !== "all" ||
    onlyFavorites ||
    customPropFilterId !== "none"

  const buildRulesFromActiveFilters = (): CollectionRule[] => {
    const rules: CollectionRule[] = []
    if (searchText.trim()) {
      rules.push({
        field: { kind: "title" },
        method: "contains",
        value: { type: "string", value: searchText.trim() },
      })
    }
    if (modeFilter !== "all") {
      rules.push({
        field: { kind: "primaryMode" },
        method: "is",
        value: { type: "string", value: modeFilter },
      })
    }
    if (tagFilter !== "all") {
      rules.push({
        field: { kind: "tags" },
        method: "includeAll",
        value: { type: "strings", value: [tagFilter] },
      })
    }
    if (folderFilter !== "all" && folderFilter !== "__root__") {
      rules.push({
        field: { kind: "folderId" },
        method: "is",
        value: { type: "string", value: folderFilter },
      })
    }
    if (onlyFavorites) {
      rules.push({
        field: { kind: "favorite" },
        method: "is",
        value: { type: "bool", value: true },
      })
    }
    if (customPropFilterId !== "none" && customPropFilterText.trim()) {
      rules.push({
        field: { kind: "customProperty", propertyId: customPropFilterId },
        method: "contains",
        value: { type: "string", value: customPropFilterText.trim() },
      })
    }
    return rules
  }

  const handleSaveAsCollection = async () => {
    const rules = buildRulesFromActiveFilters()
    const groupFieldMap: Record<Exclude<GroupKey, "none">, RuleField> = {
      mode: { kind: "primaryMode" },
      folder: { kind: "folderId" },
      favorite: { kind: "favorite" },
      tag: { kind: "tags" },
    }
    const groupByParam: GroupByParams | null =
      groupBy === "none" ? null : { field: groupFieldMap[groupBy], direction: "asc" }
    const orderByParam: OrderByParams = {
      field: { kind: sortBy },
      direction: sortDir,
    }
    await saveFiltersAsCollection({
      name: newColName.trim() || "Filtered Collection",
      rules,
      matchAll: true,
      groupBy: groupByParam,
      orderBy: orderByParam,
    })
    setSaveColOpen(false)
    setNewColName("")
  }

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  }

  const handleBatchTrash = async () => {
    const ids = [...selectedIds]
    setSelectedIds(new Set())
    for (const id of ids) {
      await trashDoc(id)
    }
    toast.success(`Moved ${ids.length} docs to Trash`)
  }

  const handleBatchPin = async () => {
    const ids = [...selectedIds]
    for (const id of ids) {
      await toggleFavorite({ kind: "doc", docId: id })
    }
    setSelectedIds(new Set())
  }

  const tagColorMap = React.useMemo(() => {
    const m = new Map<string, string>()
    for (const t of tags) m.set(t.name, t.color)
    return m
  }, [tags])

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-4 p-4 sm:p-6" data-testid="view-all-docs">
      <Paper stock="paper" tilt={false} className="flex flex-col gap-4 p-5 sm:p-6">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Icon name="file-text" size={24} className="text-ink-you" />
            <div>
              <h1 className="font-script text-3xl leading-none font-bold text-ink">All Documents</h1>
              <p className="text-sm text-ink-muted">
                {filteredDocs.length} of {docs.filter((d) => !d.isTemplate).length} active documents in{" "}
                {activeWorkspace?.meta.name ?? "workspace"}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="sm"
              variant="outline"
              onClick={() => void createDoc({ mode: "edgeless" })}
              data-testid="all-docs-new-edgeless"
            >
              <Icon name="frame" size={14} />
              <span>New Whiteboard</span>
            </Button>
            <Button
              size="sm"
              onClick={() => void createDoc({ mode: "page" })}
              data-testid="all-docs-new-page"
            >
              <Icon name="file-plus" size={14} />
              <span>New Page</span>
            </Button>
          </div>
        </div>

        {/* Filter, Group & Sort Bar */}
        <div className="flex flex-wrap items-center gap-2 rounded border border-line-soft bg-slip/80 p-2.5">
          <div className="relative min-w-[180px] flex-1">
            <Input
              value={searchText}
              onChange={(e) => setSearchText(e.target.value)}
              placeholder="Filter by title, excerpt, or tag…"
              className="h-8 text-sm"
              data-testid="all-docs-search"
            />
          </div>

          <select
            aria-label="Filter by mode"
            value={modeFilter}
            onChange={(e) => setModeFilter(e.target.value as DocMode | "all")}
            className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
          >
            <option value="all">All Modes</option>
            <option value="page">Page Only</option>
            <option value="edgeless">Edgeless Only</option>
          </select>

          <select
            aria-label="Filter by tag"
            value={tagFilter}
            onChange={(e) => setTagFilter(e.target.value)}
            className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
          >
            <option value="all">All Tags</option>
            {tags.map((t) => (
              <option key={t.id} value={t.name}>
                #{t.name}
              </option>
            ))}
          </select>

          <select
            aria-label="Filter by folder"
            value={folderFilter}
            onChange={(e) => setFolderFilter(e.target.value)}
            className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
          >
            <option value="all">All Folders</option>
            <option value="__root__">Unfiled (Root)</option>
            {folders.map((f) => (
              <option key={f.id} value={f.id}>
                {f.name}
              </option>
            ))}
          </select>

          <button
            type="button"
            onClick={() => setOnlyFavorites((v) => !v)}
            className={cn(
              "inline-flex h-8 items-center gap-1 rounded border px-2.5 font-hand text-sm font-bold transition-colors",
              onlyFavorites
                ? "ll-swipe border-ink text-ink"
                : "border-line bg-paper text-ink-soft hover:bg-paper-shade",
            )}
          >
            <Icon name="star" size={14} />
            <span>Starred</span>
          </button>

          <select
            aria-label="Template filter"
            value={templateFilter}
            onChange={(e) => setTemplateFilter(e.target.value as "hide" | "only" | "all")}
            className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
          >
            <option value="hide">Docs Only</option>
            <option value="all">Include Templates</option>
            <option value="only">Templates Only</option>
          </select>

          {customDefs.length > 0 && (
            <div className="flex items-center gap-1">
              <select
                aria-label="Filter by custom property"
                value={customPropFilterId}
                onChange={(e) => setCustomPropFilterId(e.target.value)}
                className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
              >
                <option value="none">Property…</option>
                {customDefs.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
              {customPropFilterId !== "none" && (
                <input
                  type="text"
                  value={customPropFilterText}
                  onChange={(e) => setCustomPropFilterText(e.target.value)}
                  placeholder="value…"
                  className="h-8 w-24 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
                />
              )}
            </div>
          )}
        </div>

        {/* Secondary Controls: Group, Sort, Display Mode, Save as Collection */}
        <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
          <div className="flex flex-wrap items-center gap-2">
            <label className="inline-flex items-center gap-1.5 font-hand text-ink-muted">
              <span>Group:</span>
              <select
                value={groupBy}
                onChange={(e) => setGroupBy(e.target.value as GroupKey)}
                className="h-7 rounded border border-line-soft bg-slip px-2 font-hand text-sm text-ink"
              >
                <option value="none">None</option>
                <option value="mode">Mode</option>
                <option value="folder">Folder</option>
                <option value="tag">Tag</option>
                <option value="favorite">Starred</option>
              </select>
            </label>

            <label className="inline-flex items-center gap-1.5 font-hand text-ink-muted">
              <span>Sort:</span>
              <select
                value={sortBy}
                onChange={(e) => setSortBy(e.target.value as SortKey)}
                className="h-7 rounded border border-line-soft bg-slip px-2 font-hand text-sm text-ink"
              >
                <option value="updatedAt">Updated</option>
                <option value="createdAt">Created</option>
                <option value="title">Title</option>
              </select>
              <button
                type="button"
                onClick={() => setSortDir((d) => (d === "asc" ? "desc" : "asc"))}
                className="inline-flex h-7 items-center gap-1 rounded border border-line-soft bg-slip px-2 text-ink hover:bg-paper-shade"
                title="Toggle sort direction"
              >
                <Icon name={sortDir === "asc" ? "arrow-up" : "arrow-down"} size={13} />
                <span>{sortDir === "asc" ? "Asc" : "Desc"}</span>
              </button>
            </label>

            {hasActiveFilters && (
              <button
                type="button"
                onClick={() => {
                  setSearchText("")
                  setModeFilter("all")
                  setTagFilter("all")
                  setFolderFilter("all")
                  setOnlyFavorites(false)
                  setCustomPropFilterId("none")
                  setCustomPropFilterText("")
                }}
                className="text-xs font-bold text-link hover:underline"
              >
                Reset filters
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            <Button
              size="xs"
              variant="secondary"
              onClick={() => setSaveColOpen(true)}
              data-testid="btn-save-as-collection"
            >
              <Icon name="sparkles" size={13} />
              <span>Save as New Collection</span>
            </Button>

            <div className="inline-flex rounded border border-line-soft bg-slip p-0.5">
              <button
                type="button"
                onClick={() => setDisplay("table")}
                className={cn(
                  "rounded px-2 py-1 text-xs font-bold",
                  display === "table" ? "ll-swipe text-ink" : "text-ink-muted",
                )}
                data-testid="all-docs-view-table"
                aria-label="Table view"
              >
                <Icon name="list" size={14} />
              </button>
              <button
                type="button"
                onClick={() => setDisplay("grid")}
                className={cn(
                  "rounded px-2 py-1 text-xs font-bold",
                  display === "grid" ? "ll-swipe text-ink" : "text-ink-muted",
                )}
                data-testid="all-docs-view-grid"
                aria-label="Grid view"
              >
                <Icon name="layout-grid" size={14} />
              </button>
            </div>
          </div>
        </div>

        {/* Batch Action Bar */}
        {selectedIds.size > 0 && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-ink/30 bg-hi-select/40 px-3 py-2 text-sm">
            <span className="font-hand font-bold text-ink">{selectedIds.size} selected</span>
            <div className="flex flex-wrap items-center gap-2">
              <Button size="xs" variant="outline" onClick={() => void handleBatchPin()}>
                <Icon name="star" size={13} />
                <span>Toggle Favorite</span>
              </Button>
              {folders.length > 0 && (
                <select
                  defaultValue=""
                  onChange={(e) => {
                    const target = e.target.value
                    if (!target) return
                    const ids = [...selectedIds]
                    setSelectedIds(new Set())
                    void Promise.all(
                      ids.map((id) => moveDocToFolder(id, target === "__root__" ? null : target)),
                    )
                    e.target.value = ""
                  }}
                  className="h-7 rounded border border-line bg-paper px-2 font-hand text-xs"
                >
                  <option value="">Move to folder…</option>
                  <option value="__root__">Workspace Root</option>
                  {folders.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </select>
              )}
              <Button size="xs" variant="destructive" onClick={() => void handleBatchTrash()}>
                <Icon name="trash" size={13} />
                <span>Move to Trash</span>
              </Button>
              <button
                type="button"
                onClick={() => setSelectedIds(new Set())}
                className="text-xs font-bold text-ink-muted hover:text-ink"
              >
                Clear
              </button>
            </div>
          </div>
        )}

        {/* Document Groups */}
        {filteredDocs.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-12 text-center">
            <Icon name="inbox" size={32} className="text-ink-muted opacity-70" />
            <p className="font-hand text-lg font-bold text-ink">No documents match your current filters</p>
            <Button size="sm" onClick={() => void createDoc({ mode: "page" })}>
              <Icon name="file-plus" size={14} />
              <span>Create First Document</span>
            </Button>
          </div>
        ) : (
          <div className="flex flex-col gap-5">
            {groupedDocs.map((group) => (
              <section key={group.key} className="flex flex-col gap-2">
                {groupBy !== "none" && (
                  <div className="flex items-center gap-2 border-b border-line-soft pb-1">
                    <h2 className="font-script text-xl font-bold text-ink">{group.label}</h2>
                    <Badge variant="outline" size="sm">
                      {group.docs.length}
                    </Badge>
                  </div>
                )}

                {display === "table" ? (
                  <div className="overflow-x-auto">
                    <table className="w-full border-collapse text-left font-hand text-sm">
                      <thead>
                        <tr className="border-b-2 border-line text-xs text-ink-muted uppercase">
                          <th className="w-8 py-2 pr-2">
                            <input
                              type="checkbox"
                              aria-label="Select all in group"
                              checked={
                                group.docs.length > 0 &&
                                group.docs.every((d) => selectedIds.has(d.id))
                              }
                              onChange={(e) => {
                                setSelectedIds((prev) => {
                                  const next = new Set(prev)
                                  for (const d of group.docs) {
                                    if (e.target.checked) next.add(d.id)
                                    else next.delete(d.id)
                                  }
                                  return next
                                })
                              }}
                            />
                          </th>
                          <th className="py-2 pr-3">Title</th>
                          <th className="py-2 pr-3">Mode</th>
                          <th className="hidden py-2 pr-3 md:table-cell">Tags</th>
                          <th className="hidden py-2 pr-3 sm:table-cell">Updated</th>
                          <th className="py-2 text-right">Actions</th>
                        </tr>
                      </thead>
                      <tbody>
                        {group.docs.map((doc) => (
                          <tr
                            key={doc.id}
                            className="group border-b border-line-soft/60 transition-colors hover:bg-hi-select/25"
                          >
                            <td className="py-2.5 pr-2">
                              <input
                                type="checkbox"
                                checked={selectedIds.has(doc.id)}
                                onChange={() => toggleSelect(doc.id)}
                                aria-label={`Select ${doc.title}`}
                              />
                            </td>
                            <td className="py-2.5 pr-3">
                              <button
                                type="button"
                                onClick={() => openDoc(doc.id)}
                                className="flex max-w-md items-center gap-2 text-left font-bold text-ink hover:text-link"
                              >
                                <DocIcon
                                  icon={doc.icon}
                                  fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                                  size={16}
                                  className="shrink-0 text-ink-soft"
                                />
                                <span className="truncate">{doc.title || "Untitled"}</span>
                                {doc.isJournal && (
                                  <Badge variant="secondary" size="sm">
                                    Journal
                                  </Badge>
                                )}
                                {doc.isTemplate && (
                                  <Badge variant="outline" size="sm">
                                    Template
                                  </Badge>
                                )}
                              </button>
                            </td>
                            <td className="py-2.5 pr-3">
                              <Badge variant="outline" size="sm">
                                <Icon
                                  name={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                                  size={11}
                                />
                                <span>{doc.primaryMode === "edgeless" ? "Edgeless" : "Page"}</span>
                              </Badge>
                            </td>
                            <td className="hidden py-2.5 pr-3 md:table-cell">
                              <div className="flex flex-wrap gap-1">
                                {doc.tags.map((t) => (
                                  <span
                                    key={t}
                                    className="inline-flex items-center gap-1 rounded bg-paper-shade px-1.5 py-0.5 text-xs text-ink"
                                  >
                                    <span
                                      className="inline-block size-2 rounded-full"
                                      style={{ backgroundColor: tagColorMap.get(t) ?? "var(--ll-marker)" }}
                                    />
                                    <span>{t}</span>
                                  </span>
                                ))}
                              </div>
                            </td>
                            <td className="hidden py-2.5 pr-3 text-xs text-ink-muted sm:table-cell">
                              {formatRelativeDate(doc.updatedAt)}
                            </td>
                            <td className="py-2.5 text-right">
                              <div className="inline-flex items-center gap-1">
                                <button
                                  type="button"
                                  title="Open in Center Peek"
                                  onClick={() => openDoc(doc.id, { openIn: "peek" })}
                                  className="rounded p-1 text-ink-muted hover:bg-paper-shade hover:text-ink"
                                >
                                  <Icon name="eye" size={14} />
                                </button>
                                <button
                                  type="button"
                                  title="Open in Split View"
                                  onClick={() => openDoc(doc.id, { openIn: "split" })}
                                  className="rounded p-1 text-ink-muted hover:bg-paper-shade hover:text-ink"
                                >
                                  <Icon name="layout-dashboard" size={14} />
                                </button>
                                <button
                                  type="button"
                                  title={doc.favorite ? "Unpin Favorite" : "Pin Favorite"}
                                  onClick={() => void toggleFavorite({ kind: "doc", docId: doc.id })}
                                  className={cn(
                                    "rounded p-1 hover:bg-paper-shade",
                                    doc.favorite ? "text-marker" : "text-ink-muted hover:text-ink",
                                  )}
                                >
                                  <Icon name="star" size={14} />
                                </button>
                                <button
                                  type="button"
                                  title="Duplicate"
                                  onClick={() => void duplicateDoc(doc.id)}
                                  className="rounded p-1 text-ink-muted hover:bg-paper-shade hover:text-ink"
                                >
                                  <Icon name="copy" size={14} />
                                </button>
                                <button
                                  type="button"
                                  title="Move to Trash"
                                  onClick={() => void trashDoc(doc.id)}
                                  className="rounded p-1 text-ink-muted hover:bg-paper-shade hover:text-destructive"
                                >
                                  <Icon name="trash" size={14} />
                                </button>
                              </div>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : (
                  <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                    {group.docs.map((doc) => (
                      <IndexCard
                        key={doc.id}
                        tilt={false}
                        className="min-h-44 cursor-pointer transition-transform hover:-translate-y-0.5"
                        onClick={() => openDoc(doc.id)}
                      >
                        <IndexCardHeader>
                          <div className="flex min-w-0 items-center gap-2">
                            <DocIcon
                              icon={doc.icon}
                              fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                              size={18}
                              className="shrink-0 text-ink-you"
                            />
                            <IndexCardTitle className="text-xl">{doc.title || "Untitled"}</IndexCardTitle>
                          </div>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation()
                              void toggleFavorite({ kind: "doc", docId: doc.id })
                            }}
                            className={cn(
                              "rounded p-1",
                              doc.favorite ? "text-marker" : "text-ink-muted hover:text-ink",
                            )}
                            aria-label="Toggle favorite"
                          >
                            <Icon name="star" size={15} />
                          </button>
                        </IndexCardHeader>
                        <IndexCardContent>
                          <p className="line-clamp-3 text-sm leading-snug text-ink-soft">
                            {doc.excerpt || "Empty page — click to start sketching or writing."}
                          </p>
                        </IndexCardContent>
                        <IndexCardFooter>
                          <div className="flex flex-wrap gap-1">
                            <Badge variant="outline" size="sm">
                              {doc.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                            </Badge>
                            {doc.tags.slice(0, 2).map((t) => (
                              <Badge key={t} variant="secondary" size="sm">
                                #{t}
                              </Badge>
                            ))}
                          </div>
                          <span className="text-xs">{formatRelativeDate(doc.updatedAt)}</span>
                        </IndexCardFooter>
                      </IndexCard>
                    ))}
                  </div>
                )}
              </section>
            ))}
          </div>
        )}
      </Paper>

      {/* Save Filters as Smart Collection Dialog */}
      <Dialog open={saveColOpen} onOpenChange={setSaveColOpen}>
        <DialogContent stock="slip" tilt={false} className="max-w-md">
          <DialogHeader>
            <DialogTitle>Save as Smart Collection</DialogTitle>
            <DialogDescription>
              Turns your active All Docs filter, group, and sort rules into a live Smart Collection in the sidebar.
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <label className="font-hand text-sm font-bold text-ink">Collection Name</label>
            <Input
              value={newColName}
              onChange={(e) => setNewColName(e.target.value)}
              placeholder="e.g., Design Whiteboards"
              autoFocus
              onKeyDown={(e) => {
                if (e.key === "Enter") void handleSaveAsCollection()
              }}
              data-testid="input-save-collection-name"
            />
          </div>
          <DialogFooter>
            <Button variant="outline" size="sm" onClick={() => setSaveColOpen(false)}>
              Cancel
            </Button>
            <Button
              size="sm"
              onClick={() => void handleSaveAsCollection()}
              data-testid="btn-confirm-save-collection"
            >
              <Icon name="sparkles" size={14} />
              <span>Create Collection</span>
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  )
}
