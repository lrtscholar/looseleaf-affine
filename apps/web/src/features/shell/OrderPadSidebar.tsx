import * as React from "react"
import { toast } from "sonner"

import type { FolderNode } from "@/api/types"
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
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Icon, type IconName } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Kbd } from "@/components/ui/kbd"
import { cn } from "@/lib/utils"
import { DocIcon, isMacPlatform, TAG_COLOR_SWATCHES } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

export function OrderPadSidebar({ inDrawer = false }: { inDrawer?: boolean }): React.JSX.Element {
  const {
    workspaces,
    activeWorkspace,
    docs,
    trashedDocs,
    templates,
    collections,
    tags,
    folders,
    favorites,
    activeTab,
    openView,
    openDoc,
    triggerNewDoc,
    createDoc,
    setQuickSearchOpen,
    openSettings,
    openImportExport,
    selectWorkspace,
    createWorkspace,
    updateWorkspaceMeta,
    deleteWorkspace,
    saveFiltersAsCollection,
    upsertFolder,
    deleteFolder,
    upsertTag,
    deleteTag,
    removeFavorite,
    reorderFavorite,
    setMobileDrawerOpen,
  } = useWorkspace()

  const [expandedFolders, setExpandedFolders] = React.useState<Set<string>>(
    () => new Set(folders.map((f) => f.id)),
  )
  const [newWsOpen, setNewWsOpen] = React.useState(false)
  const [newWsName, setNewWsName] = React.useState("")
  const [renameWsOpen, setRenameWsOpen] = React.useState(false)
  const [renameWsDraft, setRenameWsDraft] = React.useState("")

  const [creatingCollection, setCreatingCollection] = React.useState(false)
  const [newColName, setNewColName] = React.useState("")

  const [creatingFolderParent, setCreatingFolderParent] = React.useState<string | null | undefined>(
    undefined,
  )
  const [newFolderName, setNewFolderName] = React.useState("")
  const [renamingFolderId, setRenamingFolderId] = React.useState<string | null>(null)
  const [renameFolderDraft, setRenameFolderDraft] = React.useState("")

  const [creatingTag, setCreatingTag] = React.useState(false)
  const [newTagName, setNewTagName] = React.useState("")
  const [newTagColor, setNewTagColor] = React.useState(TAG_COLOR_SWATCHES[0].hex)

  const isMac = isMacPlatform()
  const activeTarget = activeTab?.target

  React.useEffect(() => {
    // Auto-expand newly loaded root folders on first load
    setExpandedFolders((prev) => {
      if (prev.size > 0) return prev
      return new Set(folders.map((f) => f.id))
    })
  }, [folders])

  const closeIfDrawer = () => {
    if (inDrawer) setMobileDrawerOpen(false)
  }

  const toggleFolderExpand = (id: string) => {
    setExpandedFolders((prev) => {
      const next = new Set(prev)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  }

  const handleCreateWorkspace = async () => {
    if (!newWsName.trim()) return
    await createWorkspace(newWsName.trim())
    setNewWsName("")
    setNewWsOpen(false)
  }

  const handleRenameWorkspace = async () => {
    if (!activeWorkspace || !renameWsDraft.trim()) return
    await updateWorkspaceMeta({ ...activeWorkspace.meta, name: renameWsDraft.trim() })
    setRenameWsOpen(false)
    toast.success("Workspace renamed")
  }

  const handleCreateCollection = async () => {
    if (!newColName.trim()) return
    await saveFiltersAsCollection({
      name: newColName.trim(),
      rules: [],
      matchAll: true,
    })
    setNewColName("")
    setCreatingCollection(false)
    closeIfDrawer()
  }

  const handleCreateFolder = async () => {
    if (!newFolderName.trim()) return
    const created = await upsertFolder({
      name: newFolderName.trim(),
      parentId: creatingFolderParent ?? null,
    })
    if (created && creatingFolderParent) {
      setExpandedFolders((prev) => new Set(prev).add(creatingFolderParent))
    }
    setNewFolderName("")
    setCreatingFolderParent(undefined)
  }

  const handleRenameFolder = async (folder: FolderNode) => {
    const trimmed = renameFolderDraft.trim()
    setRenamingFolderId(null)
    if (trimmed && trimmed !== folder.name) {
      await upsertFolder({ id: folder.id, name: trimmed, parentId: folder.parentId })
    }
  }

  const handleCreateTag = async () => {
    if (!newTagName.trim()) return
    await upsertTag({ name: newTagName.trim(), color: newTagColor })
    setNewTagName("")
    setCreatingTag(false)
  }

  const coreNav: ReadonlyArray<{
    id: string
    label: string
    icon: IconName
    testId: string
    badge?: number
    active: boolean
    onClick: () => void
  }> = [
    {
      id: "all-docs",
      label: "All Docs",
      icon: "file-text",
      testId: "nav-all-docs",
      badge: docs.filter((d) => !d.isTemplate).length,
      active: activeTarget?.kind === "all-docs",
      onClick: () => {
        openView({ kind: "all-docs" })
        closeIfDrawer()
      },
    },
    {
      id: "journals",
      label: "Journals",
      icon: "calendar-days",
      testId: "nav-journals",
      active: activeTarget?.kind === "journals",
      onClick: () => {
        openView({ kind: "journals" })
        closeIfDrawer()
      },
    },
    {
      id: "graph",
      label: "Knowledge Graph",
      icon: "git-branch",
      testId: "nav-graph",
      active: activeTarget?.kind === "graph",
      onClick: () => {
        openView({ kind: "graph" })
        closeIfDrawer()
      },
    },
    {
      id: "templates",
      label: "Templates",
      icon: "clipboard",
      testId: "nav-templates",
      badge: templates.length || undefined,
      active: activeTarget?.kind === "templates",
      onClick: () => {
        openView({ kind: "templates" })
        closeIfDrawer()
      },
    },
    {
      id: "trash",
      label: "Trash",
      icon: "trash",
      testId: "nav-trash",
      badge: trashedDocs.length || undefined,
      active: activeTarget?.kind === "trash",
      onClick: () => {
        openView({ kind: "trash" })
        closeIfDrawer()
      },
    },
  ]

  const renderFolderTree = (parentId: string | null, depth = 0): React.ReactNode => {
    const children = folders
      .filter((f) => f.parentId === parentId)
      .sort((a, b) => a.order - b.order || a.name.localeCompare(b.name))

    return children.map((folder) => {
      const subFolders = folders.filter((f) => f.parentId === folder.id)
      const folderDocs = docs.filter((d) => !d.isTemplate && d.folderId === folder.id)
      const expanded = expandedFolders.has(folder.id)
      const isSelected = activeTarget?.kind === "folder" && activeTarget.folderId === folder.id
      const isRenaming = renamingFolderId === folder.id

      return (
        <div key={folder.id} className="flex flex-col">
          <div
            className={cn(
              "group flex items-center gap-1 rounded px-1.5 py-1 text-sm transition-colors",
              isSelected ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/65",
            )}
            style={{ paddingLeft: `${6 + depth * 12}px` }}
          >
            <button
              type="button"
              onClick={() => toggleFolderExpand(folder.id)}
              className="flex size-5 shrink-0 items-center justify-center rounded text-ink-muted hover:text-ink"
              aria-label={expanded ? "Collapse folder" : "Expand folder"}
            >
              <Icon name={expanded ? "chevron-down" : "chevron-right"} size={13} />
            </button>

            {isRenaming ? (
              <input
                type="text"
                value={renameFolderDraft}
                onChange={(e) => setRenameFolderDraft(e.target.value)}
                autoFocus
                onBlur={() => void handleRenameFolder(folder)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleRenameFolder(folder)
                  if (e.key === "Escape") setRenamingFolderId(null)
                }}
                className="h-6 min-w-0 flex-1 rounded border border-focus bg-paper px-1.5 font-hand text-xs text-ink outline-none"
              />
            ) : (
              <button
                type="button"
                onClick={() => {
                  openView({ kind: "folder", folderId: folder.id })
                  closeIfDrawer()
                }}
                className="flex min-w-0 flex-1 items-center gap-1.5 text-left font-hand"
              >
                <Icon
                  name={expanded ? "folder-open" : "folder"}
                  size={14}
                  className="shrink-0 text-ink-you"
                />
                <span className="truncate">{folder.name}</span>
              </button>
            )}

            <div className="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100">
              <button
                type="button"
                title="New doc in folder"
                onClick={() => {
                  void createDoc({ mode: "page", folderId: folder.id })
                  closeIfDrawer()
                }}
                className="rounded p-0.5 text-ink-muted hover:text-ink"
              >
                <Icon name="file-plus" size={12} />
              </button>
              <button
                type="button"
                title="New subfolder"
                onClick={() => {
                  setCreatingFolderParent(folder.id)
                  setExpandedFolders((prev) => new Set(prev).add(folder.id))
                }}
                className="rounded p-0.5 text-ink-muted hover:text-ink"
              >
                <Icon name="folder-plus" size={12} />
              </button>
              <button
                type="button"
                title="Rename folder"
                onClick={() => {
                  setRenamingFolderId(folder.id)
                  setRenameFolderDraft(folder.name)
                }}
                className="rounded p-0.5 text-ink-muted hover:text-ink"
              >
                <Icon name="pencil" size={12} />
              </button>
              <button
                type="button"
                title="Delete folder"
                onClick={() => void deleteFolder(folder.id)}
                className="rounded p-0.5 text-ink-muted hover:text-destructive"
              >
                <Icon name="trash" size={12} />
              </button>
            </div>
          </div>

          {expanded && (
            <div className="flex flex-col">
              {creatingFolderParent === folder.id && (
                <div
                  className="my-1 flex items-center gap-1 pr-2"
                  style={{ paddingLeft: `${22 + depth * 12}px` }}
                >
                  <input
                    type="text"
                    value={newFolderName}
                    onChange={(e) => setNewFolderName(e.target.value)}
                    placeholder="Subfolder name…"
                    autoFocus
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void handleCreateFolder()
                      if (e.key === "Escape") setCreatingFolderParent(undefined)
                    }}
                    className="h-6 min-w-0 flex-1 rounded border border-line bg-paper px-1.5 font-hand text-xs"
                  />
                  <button
                    type="button"
                    onClick={() => void handleCreateFolder()}
                    className="rounded bg-marker px-1.5 py-0.5 text-[11px] font-bold text-primary-foreground"
                  >
                    Add
                  </button>
                </div>
              )}

              {subFolders.length > 0 && renderFolderTree(folder.id, depth + 1)}

              {folderDocs.map((doc) => {
                const isDocActive = activeTarget?.kind === "doc" && activeTarget.docId === doc.id
                return (
                  <button
                    key={doc.id}
                    type="button"
                    onClick={() => {
                      openDoc(doc.id)
                      closeIfDrawer()
                    }}
                    style={{ paddingLeft: `${26 + depth * 12}px` }}
                    className={cn(
                      "flex items-center gap-1.5 rounded py-1 pr-2 text-left font-hand text-xs transition-colors",
                      isDocActive ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/60",
                    )}
                  >
                    <DocIcon
                      icon={doc.icon}
                      fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                      size={13}
                      className="shrink-0 opacity-80"
                    />
                    <span className="truncate">{doc.title || "Untitled"}</span>
                  </button>
                )
              })}
            </div>
          )}
        </div>
      )
    })
  }

  const rootDocs = React.useMemo(
    () =>
      docs
        .filter((d) => !d.isTemplate && d.folderId === null)
        .sort((a, b) => new Date(b.updatedAt).getTime() - new Date(a.updatedAt).getTime()),
    [docs],
  )

  return (
    <aside
      data-testid={inDrawer ? "mobile-sidebar" : "sidebar"}
      className={cn(
        "flex h-full flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground select-none",
        inDrawer ? "w-full" : "w-64 shrink-0",
      )}
      style={{
        backgroundImage:
          "repeating-linear-gradient(to bottom, transparent 0px, transparent 29px, color-mix(in srgb, var(--ll-pad-rule) 32%, transparent) 29px, color-mix(in srgb, var(--ll-pad-rule) 32%, transparent) 30px)",
      }}
    >
      {/* Top Order-Pad Header: Workspace Switcher */}
      <div className="flex flex-col gap-2 border-b border-sidebar-border bg-sidebar/90 p-3">
        <div className="flex items-center justify-between gap-1.5">
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                data-testid="workspace-switcher"
                className="flex min-w-0 flex-1 items-center gap-2 rounded px-2 py-1.5 text-left transition-colors hover:bg-paper/70"
              >
                <span className="flex size-7 shrink-0 items-center justify-center rounded border border-ink/30 bg-marker/85 text-primary-foreground shadow-xs">
                  <DocIcon icon={activeWorkspace?.meta.icon} fallback="sparkles" size={15} />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="truncate font-script text-lg leading-tight font-bold text-ink">
                    {activeWorkspace?.meta.name ?? "Looseleaf Studio"}
                  </div>
                  <div className="truncate text-[11px] leading-none text-ink-muted">
                    Local Studio • Offline
                  </div>
                </div>
                <Icon name="chevrons-up-down" size={14} className="shrink-0 text-ink-muted" />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-60">
              <DropdownMenuLabel>Workspaces</DropdownMenuLabel>
              {workspaces.map((ws) => (
                <DropdownMenuItem
                  key={ws.id}
                  onSelect={() => void selectWorkspace(ws.id)}
                  className="flex items-center justify-between gap-2"
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <DocIcon icon={ws.meta.icon} fallback="sparkles" size={14} />
                    <span className="truncate font-bold">{ws.meta.name}</span>
                  </span>
                  {ws.id === activeWorkspace?.id && <Icon name="check" size={14} className="text-ink-you" />}
                </DropdownMenuItem>
              ))}
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={() => setNewWsOpen(true)}>
                <Icon name="plus" size={14} />
                <span>New Workspace</span>
              </DropdownMenuItem>
              {activeWorkspace && (
                <DropdownMenuItem
                  onSelect={() => {
                    setRenameWsDraft(activeWorkspace.meta.name)
                    setRenameWsOpen(true)
                  }}
                >
                  <Icon name="pencil" size={14} />
                  <span>Rename Workspace</span>
                </DropdownMenuItem>
              )}
              {activeWorkspace && workspaces.length > 1 && (
                <DropdownMenuItem
                  variant="destructive"
                  onSelect={() => void deleteWorkspace(activeWorkspace.id)}
                >
                  <Icon name="trash" size={14} />
                  <span>Delete Current Workspace</span>
                </DropdownMenuItem>
              )}
            </DropdownMenuContent>
          </DropdownMenu>
        </div>

        {/* Quick Search & + New Doc Buttons */}
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => {
              setQuickSearchOpen(true)
              closeIfDrawer()
            }}
            data-testid="btn-quick-search"
            className="flex h-8 min-w-0 flex-1 items-center justify-between gap-1.5 rounded border border-line bg-paper/90 px-2.5 font-hand text-sm text-ink-muted transition-colors hover:border-ink hover:text-ink"
          >
            <span className="flex items-center gap-1.5 truncate">
              <Icon name="search" size={14} />
              <span className="truncate">Quick Search</span>
            </span>
            <Kbd className="h-5 text-[11px]">{isMac ? "⌘K" : "Ctrl K"}</Kbd>
          </button>

          <Button
            size="sm"
            onClick={() => {
              void triggerNewDoc()
              closeIfDrawer()
            }}
            data-testid="btn-new-doc"
            title="New Document"
            className="h-8 shrink-0 px-2.5"
          >
            <Icon name="plus" size={15} />
            <span className="text-sm">New</span>
          </Button>
        </div>
      </div>

      {/* Scrollable Pad Body */}
      <div className="flex flex-1 flex-col gap-4 overflow-y-auto px-2.5 py-3">
        {/* Core Navigation */}
        <nav aria-label="Workspace navigation" className="flex flex-col gap-0.5">
          {coreNav.map((item) => (
            <button
              key={item.id}
              type="button"
              data-testid={item.testId}
              onClick={item.onClick}
              className={cn(
                "flex items-center justify-between gap-2 rounded px-2.5 py-1.5 text-left font-hand text-sm transition-colors",
                item.active ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/70 hover:text-ink",
              )}
            >
              <span className="flex items-center gap-2">
                <Icon name={item.icon} size={15} className="shrink-0" />
                <span>{item.label}</span>
              </span>
              {item.badge !== undefined && (
                <span className="ll-num text-xs text-ink-muted">{item.badge}</span>
              )}
            </button>
          ))}
        </nav>

        {/* Favorites Section */}
        {favorites.length > 0 && (
          <section className="flex flex-col gap-1">
            <div className="flex items-center justify-between px-2 font-type text-[11px] font-bold tracking-wider text-ink-muted uppercase">
              <span className="flex items-center gap-1">
                <Icon name="star" size={11} className="text-marker" />
                Favorites
              </span>
            </div>
            <div className="flex flex-col gap-0.5">
              {favorites.map((fav, idx) => {
                let label = "Pinned Item"
                let icon: string | null = "star"
                let isActive = false
                let onOpen = () => {}

                const favTarget = fav.target
                if (favTarget.kind === "doc") {
                  const targetDocId = favTarget.docId
                  const d = docs.find((x) => x.id === targetDocId)
                  if (!d) return null
                  label = d.title || "Untitled"
                  icon = d.icon
                  isActive = activeTarget?.kind === "doc" && activeTarget.docId === d.id
                  onOpen = () => {
                    openDoc(d.id)
                    closeIfDrawer()
                  }
                } else if (favTarget.kind === "collection") {
                  const targetCollectionId = favTarget.collectionId
                  const c = collections.find((x) => x.id === targetCollectionId)
                  if (!c) return null
                  label = c.name
                  icon = c.icon ?? "sparkles"
                  isActive =
                    activeTarget?.kind === "collection" && activeTarget.collectionId === c.id
                  onOpen = () => {
                    openView({ kind: "collection", collectionId: c.id })
                    closeIfDrawer()
                  }
                } else if (favTarget.kind === "folder") {
                  const targetFolderId = favTarget.folderId
                  const f = folders.find((x) => x.id === targetFolderId)
                  if (!f) return null
                  label = f.name
                  icon = "folder"
                  isActive = activeTarget?.kind === "folder" && activeTarget.folderId === f.id
                  onOpen = () => {
                    openView({ kind: "folder", folderId: f.id })
                    closeIfDrawer()
                  }
                } else if (favTarget.kind === "tag") {
                  const targetTagId = favTarget.tagId
                  const t = tags.find((x) => x.id === targetTagId)
                  if (!t) return null
                  label = `#${t.name}`
                  icon = "tag"
                  isActive = activeTarget?.kind === "tags" && activeTarget.tagId === t.id
                  onOpen = () => {
                    openView({ kind: "tags", tagId: t.id })
                    closeIfDrawer()
                  }
                }

                return (
                  <div
                    key={fav.id}
                    className={cn(
                      "group flex items-center gap-1 rounded px-2 py-1 text-sm transition-colors",
                      isActive ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/70",
                    )}
                  >
                    <button
                      type="button"
                      onClick={onOpen}
                      className="flex min-w-0 flex-1 items-center gap-2 text-left font-hand"
                    >
                      <DocIcon icon={icon} fallback="file-text" size={14} className="shrink-0" />
                      <span className="truncate">{label}</span>
                    </button>
                    <div className="flex shrink-0 items-center opacity-0 transition-opacity group-hover:opacity-100">
                      {idx > 0 && (
                        <button
                          type="button"
                          onClick={() => void reorderFavorite(fav.id, "up")}
                          title="Move up"
                          className="rounded p-0.5 text-ink-muted hover:text-ink"
                        >
                          <Icon name="arrow-up" size={11} />
                        </button>
                      )}
                      {idx < favorites.length - 1 && (
                        <button
                          type="button"
                          onClick={() => void reorderFavorite(fav.id, "down")}
                          title="Move down"
                          className="rounded p-0.5 text-ink-muted hover:text-ink"
                        >
                          <Icon name="arrow-down" size={11} />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => void removeFavorite(fav.id)}
                        title="Unpin"
                        className="rounded p-0.5 text-ink-muted hover:text-destructive"
                      >
                        <Icon name="x" size={11} />
                      </button>
                    </div>
                  </div>
                )
              })}
            </div>
          </section>
        )}

        {/* Collections Section */}
        <section className="flex flex-col gap-1">
          <div className="flex items-center justify-between px-2 font-type text-[11px] font-bold tracking-wider text-ink-muted uppercase">
            <span>Collections</span>
            <button
              type="button"
              onClick={() => setCreatingCollection((v) => !v)}
              title="New Collection"
              data-testid="btn-sidebar-new-collection"
              className="rounded p-0.5 text-ink-muted hover:bg-paper hover:text-ink"
            >
              <Icon name="plus" size={13} />
            </button>
          </div>

          {creatingCollection && (
            <div className="flex items-center gap-1 px-2 py-1">
              <input
                type="text"
                value={newColName}
                onChange={(e) => setNewColName(e.target.value)}
                placeholder="Collection name…"
                autoFocus
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleCreateCollection()
                  if (e.key === "Escape") setCreatingCollection(false)
                }}
                className="h-6 min-w-0 flex-1 rounded border border-line bg-paper px-1.5 font-hand text-xs"
              />
              <button
                type="button"
                onClick={() => void handleCreateCollection()}
                className="rounded bg-marker px-1.5 py-0.5 text-[11px] font-bold text-primary-foreground"
              >
                Add
              </button>
            </div>
          )}

          <div className="flex flex-col gap-0.5">
            {collections.map((col) => {
              const active =
                activeTarget?.kind === "collection" && activeTarget.collectionId === col.id
              return (
                <button
                  key={col.id}
                  type="button"
                  onClick={() => {
                    openView({ kind: "collection", collectionId: col.id })
                    closeIfDrawer()
                  }}
                  className={cn(
                    "flex items-center gap-2 rounded px-2.5 py-1 text-left font-hand text-sm transition-colors",
                    active ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/70",
                  )}
                >
                  <DocIcon icon={col.icon} fallback="sparkles" size={14} className="shrink-0 text-ink-you" />
                  <span className="truncate">{col.name}</span>
                </button>
              )
            })}
          </div>
        </section>

        {/* Organize / Folders Nested Tree */}
        <section className="flex flex-col gap-1">
          <div className="flex items-center justify-between px-2 font-type text-[11px] font-bold tracking-wider text-ink-muted uppercase">
            <span>Organize</span>
            <button
              type="button"
              onClick={() =>
                setCreatingFolderParent((curr) => (curr === null ? undefined : null))
              }
              title="New Folder"
              data-testid="btn-sidebar-new-folder"
              className="rounded p-0.5 text-ink-muted hover:bg-paper hover:text-ink"
            >
              <Icon name="folder-plus" size={13} />
            </button>
          </div>

          {creatingFolderParent === null && (
            <div className="flex items-center gap-1 px-2 py-1">
              <input
                type="text"
                value={newFolderName}
                onChange={(e) => setNewFolderName(e.target.value)}
                placeholder="Folder name…"
                autoFocus
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleCreateFolder()
                  if (e.key === "Escape") setCreatingFolderParent(undefined)
                }}
                className="h-6 min-w-0 flex-1 rounded border border-line bg-paper px-1.5 font-hand text-xs"
              />
              <button
                type="button"
                onClick={() => void handleCreateFolder()}
                className="rounded bg-marker px-1.5 py-0.5 text-[11px] font-bold text-primary-foreground"
              >
                Add
              </button>
            </div>
          )}

          <div className="flex flex-col gap-0.5">
            {renderFolderTree(null, 0)}

            {/* Root / Unfiled Documents */}
            {rootDocs.map((doc) => {
              const isDocActive = activeTarget?.kind === "doc" && activeTarget.docId === doc.id
              return (
                <button
                  key={doc.id}
                  type="button"
                  data-testid={`sidebar-doc-${doc.id}`}
                  onClick={() => {
                    openDoc(doc.id)
                    closeIfDrawer()
                  }}
                  className={cn(
                    "flex items-center gap-2 rounded px-2.5 py-1 text-left font-hand text-sm transition-colors",
                    isDocActive ? "ll-swipe font-bold text-ink" : "text-ink-soft hover:bg-paper/70",
                  )}
                >
                  <DocIcon
                    icon={doc.icon}
                    fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                    size={14}
                    className="shrink-0 text-ink-soft"
                  />
                  <span className="truncate">{doc.title || "Untitled"}</span>
                </button>
              )
            })}
          </div>
        </section>

        {/* Tags Section */}
        <section className="flex flex-col gap-1">
          <div className="flex items-center justify-between px-2 font-type text-[11px] font-bold tracking-wider text-ink-muted uppercase">
            <button
              type="button"
              onClick={() => {
                openView({ kind: "tags" })
                closeIfDrawer()
              }}
              className="hover:text-ink"
            >
              Tags
            </button>
            <button
              type="button"
              onClick={() => setCreatingTag((v) => !v)}
              title="New Tag"
              data-testid="btn-sidebar-new-tag"
              className="rounded p-0.5 text-ink-muted hover:bg-paper hover:text-ink"
            >
              <Icon name="plus" size={13} />
            </button>
          </div>

          {creatingTag && (
            <div className="flex flex-col gap-1.5 rounded border border-line-soft bg-paper/90 p-2">
              <div className="flex items-center gap-1">
                <input
                  type="text"
                  value={newTagName}
                  onChange={(e) => setNewTagName(e.target.value)}
                  placeholder="Tag name…"
                  autoFocus
                  onKeyDown={(e) => {
                    if (e.key === "Enter") void handleCreateTag()
                    if (e.key === "Escape") setCreatingTag(false)
                  }}
                  className="h-6 min-w-0 flex-1 rounded border border-line bg-slip px-1.5 font-hand text-xs"
                />
                <button
                  type="button"
                  onClick={() => void handleCreateTag()}
                  className="rounded bg-marker px-1.5 py-0.5 text-[11px] font-bold text-primary-foreground"
                >
                  Add
                </button>
              </div>
              <div className="flex flex-wrap gap-1">
                {TAG_COLOR_SWATCHES.slice(0, 6).map((sw) => (
                  <button
                    key={sw.hex}
                    type="button"
                    onClick={() => setNewTagColor(sw.hex)}
                    className={cn(
                      "size-4 rounded-full border",
                      newTagColor === sw.hex ? "border-ink" : "border-transparent",
                    )}
                    style={{ backgroundColor: sw.hex }}
                  />
                ))}
              </div>
            </div>
          )}

          <div className="flex flex-wrap gap-1 px-1.5">
            {tags.map((tag) => {
              const active = activeTarget?.kind === "tags" && activeTarget.tagId === tag.id
              return (
                <div
                  key={tag.id}
                  className={cn(
                    "group inline-flex items-center gap-1 rounded border px-2 py-0.5 font-hand text-xs transition-colors",
                    active
                      ? "ll-swipe border-ink font-bold text-ink"
                      : "border-line-soft bg-paper/75 text-ink-soft hover:border-ink",
                  )}
                >
                  <button
                    type="button"
                    onClick={() => {
                      openView({ kind: "tags", tagId: tag.id })
                      closeIfDrawer()
                    }}
                    className="inline-flex items-center gap-1"
                  >
                    <span
                      className="inline-block size-2 rounded-full"
                      style={{ backgroundColor: tag.color }}
                    />
                    <span>{tag.name}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => void deleteTag(tag.id)}
                    title={`Delete tag ${tag.name}`}
                    className="hidden text-ink-muted hover:text-destructive group-hover:inline-flex"
                  >
                    <Icon name="x" size={10} />
                  </button>
                </div>
              )
            })}
          </div>
        </section>
      </div>

      {/* Bottom Sticky Footer: Settings & Import/Export */}
      <div className="flex items-center justify-between gap-1 border-t border-sidebar-border bg-sidebar/95 p-2">
        <button
          type="button"
          data-testid="nav-settings"
          onClick={() => {
            openSettings("appearance")
            closeIfDrawer()
          }}
          className="flex flex-1 items-center gap-1.5 rounded px-2.5 py-1.5 font-hand text-sm font-bold text-ink-soft transition-colors hover:bg-paper/80 hover:text-ink"
        >
          <Icon name="settings" size={15} />
          <span>Settings</span>
        </button>

        <button
          type="button"
          data-testid="nav-import-export"
          onClick={() => {
            openImportExport("import")
            closeIfDrawer()
          }}
          className="flex items-center gap-1.5 rounded px-2.5 py-1.5 font-hand text-sm font-bold text-ink-soft transition-colors hover:bg-paper/80 hover:text-ink"
          title="Import / Export"
        >
          <Icon name="upload" size={15} />
          <span>I/O</span>
        </button>
      </div>

      {/* New Workspace Dialog */}
      <Dialog open={newWsOpen} onOpenChange={setNewWsOpen}>
        <DialogContent stock="slip" tilt={false} className="max-w-sm">
          <DialogHeader>
            <DialogTitle>New Local Workspace</DialogTitle>
            <DialogDescription>
              Create an isolated offline studio with its own documents, folders, tags, and settings.
            </DialogDescription>
          </DialogHeader>
          <Input
            value={newWsName}
            onChange={(e) => setNewWsName(e.target.value)}
            placeholder="e.g., Research Notebook"
            autoFocus
            onKeyDown={(e) => {
              if (e.key === "Enter") void handleCreateWorkspace()
            }}
          />
          <DialogFooter>
            <Button variant="outline" size="sm" onClick={() => setNewWsOpen(false)}>
              Cancel
            </Button>
            <Button size="sm" onClick={() => void handleCreateWorkspace()}>
              Create Workspace
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* Rename Workspace Dialog */}
      <Dialog open={renameWsOpen} onOpenChange={setRenameWsOpen}>
        <DialogContent stock="slip" tilt={false} className="max-w-sm">
          <DialogHeader>
            <DialogTitle>Rename Workspace</DialogTitle>
            <DialogDescription>Update the display name for this local studio.</DialogDescription>
          </DialogHeader>
          <Input
            value={renameWsDraft}
            onChange={(e) => setRenameWsDraft(e.target.value)}
            autoFocus
            onKeyDown={(e) => {
              if (e.key === "Enter") void handleRenameWorkspace()
            }}
          />
          <DialogFooter>
            <Button variant="outline" size="sm" onClick={() => setRenameWsOpen(false)}>
              Cancel
            </Button>
            <Button size="sm" onClick={() => void handleRenameWorkspace()}>
              Save Name
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </aside>
  )
}
