import * as React from "react"

import { Button } from "@/components/ui/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Icon, type IconName } from "@/components/ui/icon"
import { cn } from "@/lib/utils"
import { DocIcon } from "@/store/iconSafety"
import { type ViewTarget, useWorkspace } from "@/store/workspaceStore"

export function TopWorkbenchBar(): React.JSX.Element {
  const {
    docs,
    collections,
    folders,
    tags,
    tabs,
    activeTabId,
    activeDocId,
    activeDocBundle,
    activeDocMode,
    splitPane,
    sidebarOpen,
    setSidebarOpen,
    inspectorOpen,
    setInspectorOpen,
    activateTab,
    closeTab,
    openView,
    openDoc,
    goBack,
    goForward,
    canGoBack,
    canGoForward,
    toggleSplitView,
    openInSplitView,
    setDocMode,
    updateDocMeta,
    undoDoc,
    redoDoc,
    toggleFavorite,
    duplicateDoc,
    saveDocAsTemplate,
    trashDoc,
    exportDocFile,
    requestPresentation,
    triggerNewDoc,
    openSettings,
    aiCopilotOpen,
    toggleAiCopilot,
  } = useWorkspace()

  const [titleDraft, setTitleDraft] = React.useState("")
  const [editingTitle, setEditingTitle] = React.useState(false)

  const doc = activeDocBundle?.doc ?? null
  const docSummary = activeDocId ? docs.find((d) => d.id === activeDocId) : null
  const currentTitle = doc?.meta.title ?? docSummary?.title ?? ""
  const currentIcon = doc?.meta.icon ?? docSummary?.icon ?? null
  const isFavorite = doc?.meta.favorite ?? docSummary?.favorite ?? false
  const folder =
    doc?.meta.folderId ? folders.find((f) => f.id === doc.meta.folderId) : null

  React.useEffect(() => {
    setTitleDraft(currentTitle)
    setEditingTitle(false)
  }, [activeDocId, currentTitle])

  const describeTarget = (target: ViewTarget): { label: string; icon: string | null; fallback: IconName } => {
    switch (target.kind) {
      case "doc": {
        const d = docs.find((x) => x.id === target.docId)
        return {
          label: d?.title || "Untitled",
          icon: d?.icon ?? null,
          fallback: d?.primaryMode === "edgeless" ? "frame" : "file-text",
        }
      }
      case "all-docs":
        return { label: "All Docs", icon: "file-text", fallback: "file-text" }
      case "journals":
        return { label: "Journals", icon: "calendar-days", fallback: "calendar-days" }
      case "graph":
        return { label: "Knowledge Graph", icon: "git-branch", fallback: "git-branch" }
      case "templates":
        return { label: "Templates", icon: "clipboard", fallback: "clipboard" }
      case "trash":
        return { label: "Trash", icon: "trash", fallback: "trash" }
      case "collection": {
        const c = collections.find((x) => x.id === target.collectionId)
        return { label: c?.name ?? "Collection", icon: c?.icon ?? "sparkles", fallback: "sparkles" }
      }
      case "tags": {
        const t = target.tagId ? tags.find((x) => x.id === target.tagId) : null
        return { label: t ? `#${t.name}` : "Tags", icon: "tag", fallback: "tag" }
      }
      case "folder": {
        const f = folders.find((x) => x.id === target.folderId)
        return { label: f?.name ?? "Folder", icon: "folder", fallback: "folder" }
      }
    }
  }

  const commitTitle = () => {
    setEditingTitle(false)
    if (activeDocId && titleDraft.trim() && titleDraft.trim() !== currentTitle) {
      void updateDocMeta(activeDocId, { title: titleDraft.trim() })
    } else {
      setTitleDraft(currentTitle)
    }
  }

  return (
    <header className="hidden flex-col border-b border-line-soft bg-slip/95 backdrop-blur-xs md:flex">
      {/* Row 1: Multi-Tab Bar + Sidebar / History / Split Controls */}
      <div className="flex h-9 items-center gap-1 border-b border-line-soft/60 px-2">
        <button
          type="button"
          onClick={() => setSidebarOpen((v) => !v)}
          data-testid="btn-toggle-sidebar"
          title={sidebarOpen ? "Collapse Sidebar" : "Expand Sidebar"}
          className="flex size-7 shrink-0 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink"
        >
          <Icon name={sidebarOpen ? "panel-left-close" : "panel-left-open"} size={15} />
        </button>

        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            disabled={!canGoBack("primary")}
            onClick={() => goBack("primary")}
            title="Back"
            className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink disabled:opacity-35"
          >
            <Icon name="arrow-left" size={14} />
          </button>
          <button
            type="button"
            disabled={!canGoForward("primary")}
            onClick={() => goForward("primary")}
            title="Forward"
            className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink disabled:opacity-35"
          >
            <Icon name="arrow-right" size={14} />
          </button>
        </div>

        {/* Multi-Tab Strip */}
        <div
          className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto px-1"
          role="tablist"
          data-testid="workbench-tab-bar"
        >
          {tabs.map((tab) => {
            const info = describeTarget(tab.target)
            const active = tab.id === activeTabId
            return (
              <div
                key={tab.id}
                role="tab"
                aria-selected={active}
                data-testid={`workbench-tab-${tab.id}`}
                onClick={() => activateTab(tab.id)}
                className={cn(
                  "group flex h-7 max-w-[190px] min-w-[96px] shrink-0 cursor-pointer items-center gap-1.5 rounded-t border-b-2 px-2.5 font-hand text-xs transition-colors",
                  active
                    ? "border-marker bg-paper font-bold text-ink shadow-xs"
                    : "border-transparent text-ink-muted hover:bg-paper/60 hover:text-ink",
                )}
              >
                <DocIcon icon={info.icon} fallback={info.fallback} size={13} className="shrink-0" />
                <span className="min-w-0 flex-1 truncate">{info.label}</span>
                {tabs.length > 1 && (
                  <button
                    type="button"
                    aria-label={`Close tab ${info.label}`}
                    onClick={(e) => {
                      e.stopPropagation()
                      closeTab(tab.id)
                    }}
                    className="rounded p-0.5 text-ink-muted opacity-60 hover:bg-paper-shade hover:text-ink hover:opacity-100"
                  >
                    <Icon name="x" size={11} />
                  </button>
                )}
              </div>
            )
          })}

          <button
            type="button"
            onClick={() => openView({ kind: "all-docs" }, { newTab: true })}
            title="New Tab"
            data-testid="btn-new-tab"
            className="flex size-6 shrink-0 items-center justify-center rounded text-ink-muted hover:bg-paper-shade hover:text-ink"
          >
            <Icon name="plus" size={13} />
          </button>
        </div>

        {/* Split View, AI Copilot & Quick Theme / Shortcuts Triggers */}
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={toggleAiCopilot}
            data-testid="btn-ai-copilot"
            title={aiCopilotOpen ? "Close AI Copilot (Ctrl/Cmd+J)" : "Open AI Copilot (Ctrl/Cmd+J)"}
            aria-pressed={aiCopilotOpen}
            className={cn(
              "inline-flex h-7 items-center gap-1 rounded border px-2 font-hand text-xs font-bold transition-colors",
              aiCopilotOpen
                ? "border-ink-you bg-sticky-blue/75 text-ink"
                : "border-ink-you/40 bg-paper/70 text-ink-you hover:border-ink-you hover:bg-sticky-blue/40",
            )}
          >
            <Icon name="sparkles" size={13} />
            <span>AI</span>
          </button>

          <button
            type="button"
            onClick={toggleSplitView}
            data-testid="btn-split-view"
            title={splitPane.open ? "Close Split View" : "Toggle Split View"}
            className={cn(
              "inline-flex h-7 items-center gap-1 rounded px-2 font-hand text-xs font-bold transition-colors",
              splitPane.open
                ? "ll-swipe text-ink"
                : "text-ink-soft hover:bg-paper-shade hover:text-ink",
            )}
          >
            <Icon name="layout-dashboard" size={14} />
            <span className="hidden lg:inline">Split</span>
          </button>

          <button
            type="button"
            onClick={() => openSettings("shortcuts")}
            title="Keyboard Shortcuts (?)"
            className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink"
          >
            <Icon name="circle-question-mark" size={14} />
          </button>
        </div>
      </div>

      {/* Row 2: Document Chrome (Breadcrumb + Centered Page/Edgeless Switch Pill + Actions) */}
      {activeDocId && (
        <div className="grid h-11 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 px-3">
          {/* Left: Editable Title Breadcrumb */}
          <div className="flex min-w-0 items-center gap-1.5 text-sm">
            {folder && (
              <>
                <button
                  type="button"
                  onClick={() => openView({ kind: "folder", folderId: folder.id })}
                  className="inline-flex max-w-[120px] items-center gap-1 truncate font-hand text-xs text-ink-muted hover:text-link"
                >
                  <Icon name="folder" size={12} />
                  <span className="truncate">{folder.name}</span>
                </button>
                <span className="text-ink-muted">/</span>
              </>
            )}

            <DocIcon
              icon={currentIcon}
              fallback={activeDocMode === "edgeless" ? "frame" : "file-text"}
              size={15}
              className="shrink-0 text-ink-you"
            />
            {editingTitle ? (
              <input
                type="text"
                value={titleDraft}
                onChange={(e) => setTitleDraft(e.target.value)}
                onBlur={commitTitle}
                autoFocus
                onKeyDown={(e) => {
                  if (e.key === "Enter") commitTitle()
                  if (e.key === "Escape") {
                    setTitleDraft(currentTitle)
                    setEditingTitle(false)
                  }
                }}
                className="h-7 min-w-[140px] max-w-xs rounded border border-focus bg-paper px-2 font-hand text-sm font-bold text-ink outline-none"
              />
            ) : (
              <button
                type="button"
                onClick={() => setEditingTitle(true)}
                title="Click to rename document"
                className="truncate rounded px-1 py-0.5 font-hand text-sm font-bold text-ink hover:bg-paper-shade"
                data-testid="topbar-doc-title"
              >
                {currentTitle || "Untitled"}
              </button>
            )}
          </div>

          {/* Center: Authentic AFFiNE-style Page ⇄ Edgeless Mode Switch Pill */}
          <div
            role="group"
            aria-label="Document mode switcher"
            className="inline-flex items-center gap-0.5 rounded-full border-2 border-ink/75 bg-paper p-0.5 shadow-xs"
          >
            <button
              type="button"
              data-testid="mode-switch-page"
              aria-pressed={activeDocMode === "page"}
              onClick={() => void setDocMode(activeDocId, "page")}
              className={cn(
                "inline-flex h-7 items-center gap-1.5 rounded-full px-3 font-hand text-xs font-bold transition-all",
                activeDocMode === "page"
                  ? "bg-marker text-primary-foreground shadow-xs"
                  : "text-ink-soft hover:bg-paper-shade hover:text-ink",
              )}
            >
              <Icon name="file-text" size={13} />
              <span>Page</span>
            </button>
            <button
              type="button"
              data-testid="mode-switch-edgeless"
              aria-pressed={activeDocMode === "edgeless"}
              onClick={() => void setDocMode(activeDocId, "edgeless")}
              className={cn(
                "inline-flex h-7 items-center gap-1.5 rounded-full px-3 font-hand text-xs font-bold transition-all",
                activeDocMode === "edgeless"
                  ? "bg-marker text-primary-foreground shadow-xs"
                  : "text-ink-soft hover:bg-paper-shade hover:text-ink",
              )}
            >
              <Icon name="frame" size={13} />
              <span>Edgeless</span>
            </button>
          </div>

          {/* Right: Undo/Redo, Favorite, Present, Doc Actions, Inspector */}
          <div className="flex items-center justify-end gap-1">
            <button
              type="button"
              disabled={!activeDocBundle?.canUndo}
              onClick={() => void undoDoc(activeDocId)}
              title="Undo"
              data-testid="btn-undo"
              className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink disabled:opacity-35"
            >
              <Icon name="undo-2" size={14} />
            </button>
            <button
              type="button"
              disabled={!activeDocBundle?.canRedo}
              onClick={() => void redoDoc(activeDocId)}
              title="Redo"
              data-testid="btn-redo"
              className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink disabled:opacity-35"
            >
              <Icon name="redo-2" size={14} />
            </button>

            <button
              type="button"
              onClick={() => void toggleFavorite({ kind: "doc", docId: activeDocId })}
              title={isFavorite ? "Unpin Favorite" : "Add to Favorites"}
              data-testid="btn-favorite-doc"
              className={cn(
                "flex size-7 items-center justify-center rounded hover:bg-paper-shade",
                isFavorite ? "text-marker" : "text-ink-soft hover:text-ink",
              )}
            >
              <Icon name="star" size={15} />
            </button>

            {activeDocMode === "edgeless" && (
              <Button
                size="xs"
                variant="secondary"
                onClick={requestPresentation}
                data-testid="topbar-btn-present"
              >
                <Icon name="play" size={12} />
                <span>Present</span>
              </Button>
            )}

            {/* Doc Actions Menu */}
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <button
                  type="button"
                  data-testid="btn-doc-actions"
                  title="Document Actions"
                  className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper-shade hover:text-ink"
                >
                  <Icon name="ellipsis" size={16} />
                </button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end" className="w-56">
                <DropdownMenuLabel>Document Actions</DropdownMenuLabel>
                <DropdownMenuItem onSelect={() => void duplicateDoc(activeDocId)}>
                  <Icon name="copy" size={14} />
                  <span>Duplicate</span>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void saveDocAsTemplate(activeDocId)}>
                  <Icon name="clipboard" size={14} />
                  <span>Save as Template</span>
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() => openInSplitView({ kind: "doc", docId: activeDocId })}
                >
                  <Icon name="layout-dashboard" size={14} />
                  <span>Open in Split View</span>
                </DropdownMenuItem>
                <DropdownMenuItem
                  onSelect={() => openDoc(activeDocId, { openIn: "peek" })}
                >
                  <Icon name="eye" size={14} />
                  <span>Open in Center Peek</span>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void triggerNewDoc()}>
                  <Icon name="file-plus" size={14} />
                  <span>New Document</span>
                </DropdownMenuItem>

                <DropdownMenuSeparator />
                <DropdownMenuLabel>Export</DropdownMenuLabel>
                <DropdownMenuItem onSelect={() => void exportDocFile(activeDocId, "markdown")}>
                  <Icon name="file-text" size={14} />
                  <span>Export Markdown (.md)</span>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void exportDocFile(activeDocId, "html")}>
                  <Icon name="file-code" size={14} />
                  <span>Export HTML (.html)</span>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void exportDocFile(activeDocId, "json")}>
                  <Icon name="save" size={14} />
                  <span>Export JSON Snapshot</span>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void exportDocFile(activeDocId, "svg")}>
                  <Icon name="frame" size={14} />
                  <span>Export Edgeless SVG</span>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => window.print()}>
                  <Icon name="receipt" size={14} />
                  <span>Print / Save as PDF</span>
                </DropdownMenuItem>

                <DropdownMenuSeparator />
                <DropdownMenuItem
                  variant="destructive"
                  onSelect={() => void trashDoc(activeDocId)}
                >
                  <Icon name="trash" size={14} />
                  <span>Move to Trash</span>
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>

            <button
              type="button"
              onClick={() => setInspectorOpen((v) => !v)}
              data-testid="btn-inspector"
              title={inspectorOpen ? "Close Inspector" : "Open Right Inspector"}
              className={cn(
                "inline-flex h-7 items-center gap-1 rounded px-2 font-hand text-xs font-bold transition-colors",
                inspectorOpen
                  ? "ll-swipe text-ink"
                  : "text-ink-soft hover:bg-paper-shade hover:text-ink",
              )}
            >
              <Icon name="info" size={14} />
              <span className="hidden xl:inline">Inspector</span>
            </button>
          </div>
        </div>
      )}
    </header>
  )
}
