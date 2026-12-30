import * as React from "react"
import { toast } from "sonner"

import { rpcExpect } from "@/api/client"
import type { DocMode, SearchHit, Theme } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Icon, type IconName } from "@/components/ui/icon"
import { Kbd } from "@/components/ui/kbd"
import { cn } from "@/lib/utils"
import { DocIcon, formatRelativeDate, isMacPlatform, parseHighlightSnippet } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

interface QuickActionItem {
  id: string
  label: string
  hint?: string
  icon: IconName
  keywords: string
  run: () => void | Promise<void>
}

export function QuickSearchPalette(): React.JSX.Element {
  const {
    activeWorkspaceId,
    activeWorkspace,
    activeDocId,
    docs,
    tags,
    quickSearchOpen,
    setQuickSearchOpen,
    openDoc,
    openView,
    createDoc,
    openTodayJournal,
    setTheme,
    toggleSplitView,
    setSidebarOpen,
    openSettings,
    openImportExport,
    exportDocFile,
  } = useWorkspace()

  const [query, setQuery] = React.useState("")
  const [modeFilter, setModeFilter] = React.useState<DocMode | "all">("all")
  const [tagFilter, setTagFilter] = React.useState<string | null>(null)
  const [hits, setHits] = React.useState<SearchHit[]>([])
  const [searching, setSearching] = React.useState(false)
  const [selectedIndex, setSelectedIndex] = React.useState(0)

  const inputRef = React.useRef<HTMLInputElement | null>(null)
  const isMac = isMacPlatform()
  const modKey = isMac ? "⌘" : "Ctrl"

  React.useEffect(() => {
    if (quickSearchOpen) {
      setSelectedIndex(0)
      const t = setTimeout(() => inputRef.current?.focus(), 30)
      return () => clearTimeout(t)
    } else {
      setQuery("")
      setModeFilter("all")
      setTagFilter(null)
    }
  }, [quickSearchOpen])

  // Debounced Rust FTS5 search RPC
  React.useEffect(() => {
    if (!quickSearchOpen || !activeWorkspaceId) return
    const trimmed = query.trim()
    if (!trimmed) {
      setHits([])
      setSearching(false)
      return
    }

    let cancelled = false
    setSearching(true)
    const timer = setTimeout(async () => {
      try {
        const res = await rpcExpect(
          {
            op: "search",
            params: {
              workspaceId: activeWorkspaceId,
              query: {
                query: trimmed,
                mode: modeFilter === "all" ? null : modeFilter,
                tagIds: tagFilter ? [tagFilter] : [],
                includeTrashed: false,
                limit: 25,
                offset: 0,
              },
            },
          },
          "searchHits",
        )
        if (!cancelled) {
          setHits(res.value)
          setSelectedIndex(0)
        }
      } catch (err) {
        if (!cancelled) {
          console.error("Search RPC failed", err)
          setHits([])
        }
      } finally {
        if (!cancelled) setSearching(false)
      }
    }, 120)

    return () => {
      cancelled = true
      clearTimeout(timer)
    }
  }, [quickSearchOpen, activeWorkspaceId, query, modeFilter, tagFilter])

  const quickActions = React.useMemo<QuickActionItem[]>(() => {
    const close = () => setQuickSearchOpen(false)
    const themeSwitch = (t: Theme, label: string) => () => {
      close()
      void setTheme(t)
      toast.success(`Switched theme to ${label}`)
    }

    const actions: QuickActionItem[] = [
      {
        id: "act-new-page",
        label: "Create Page Document",
        hint: `${modKey}+N`,
        icon: "file-plus",
        keywords: "new page doc document create note write",
        run: () => {
          close()
          void createDoc({ mode: "page" })
        },
      },
      {
        id: "act-new-edgeless",
        label: "Create Edgeless Whiteboard",
        icon: "frame",
        keywords: "new whiteboard canvas edgeless board draw mindmap",
        run: () => {
          close()
          void createDoc({ mode: "edgeless" })
        },
      },
      {
        id: "act-today-journal",
        label: "Open Today's Journal",
        icon: "calendar-check",
        keywords: "journal daily note today date diary",
        run: () => {
          close()
          void openTodayJournal()
        },
      },
      {
        id: "act-toggle-split",
        label: "Toggle Split View",
        icon: "layout-dashboard",
        keywords: "split pane side by side dual view",
        run: () => {
          close()
          toggleSplitView()
        },
      },
      {
        id: "act-toggle-sidebar",
        label: "Toggle Order-Pad Sidebar",
        hint: `${modKey}+\\`,
        icon: "panel-left",
        keywords: "sidebar hide show panel navigation",
        run: () => {
          close()
          setSidebarOpen((v) => !v)
        },
      },
      {
        id: "act-graph",
        label: "Open Knowledge Graph",
        icon: "git-branch",
        keywords: "graph links backlinks network nodes map",
        run: () => {
          close()
          openView({ kind: "graph" })
        },
      },
      {
        id: "act-settings",
        label: "Open Workspace Settings",
        icon: "settings",
        keywords: "settings preferences theme paper font appearance",
        run: () => {
          close()
          openSettings("appearance")
        },
      },
      {
        id: "act-shortcuts",
        label: "View Keyboard Shortcuts",
        hint: `${modKey}+/`,
        icon: "command",
        keywords: "keyboard shortcuts hotkeys help cheatsheet",
        run: () => {
          close()
          openSettings("shortcuts")
        },
      },
      {
        id: "act-import",
        label: "Import Markdown / JSON / ZIP / XMind",
        icon: "upload",
        keywords: "import markdown md html json zip backup xmind mindmap outline",
        run: () => {
          close()
          openImportExport("import")
        },
      },
    ]

    if (activeDocId) {
      actions.push({
        id: "act-export-md",
        label: "Export Current Doc as Markdown",
        icon: "download",
        keywords: "export markdown md download save file",
        run: () => {
          close()
          void exportDocFile(activeDocId, "markdown")
        },
      })
    }

    const currentTheme = activeWorkspace?.settings.theme
    if (currentTheme !== "lightDesk") {
      actions.push({
        id: "act-theme-light",
        label: "Switch Theme: Light Desk",
        icon: "sun",
        keywords: "theme light desk notebook day paper",
        run: themeSwitch("lightDesk", "Light Desk"),
      })
    }
    if (currentTheme !== "darkChalkboard") {
      actions.push({
        id: "act-theme-dark",
        label: "Switch Theme: Dark Chalkboard",
        icon: "moon",
        keywords: "theme dark chalkboard night mode",
        run: themeSwitch("darkChalkboard", "Dark Chalkboard"),
      })
    }
    if (currentTheme !== "forest") {
      actions.push({
        id: "act-theme-forest",
        label: "Switch Theme: Forest Stationery",
        icon: "map",
        keywords: "theme forest green nature stationery",
        run: themeSwitch("forest", "Forest"),
      })
    }
    if (currentTheme !== "zine") {
      actions.push({
        id: "act-theme-zine",
        label: "Switch Theme: Zine Risograph",
        icon: "sparkles",
        keywords: "theme zine lilac risograph pink purple",
        run: themeSwitch("zine", "Zine"),
      })
    }

    return actions
  }, [
    activeDocId,
    activeWorkspace?.settings.theme,
    createDoc,
    exportDocFile,
    modKey,
    openImportExport,
    openSettings,
    openTodayJournal,
    openView,
    setQuickSearchOpen,
    setSidebarOpen,
    setTheme,
    toggleSplitView,
  ])

  const filteredActions = React.useMemo(() => {
    const q = query.trim().toLowerCase()
    if (!q) return quickActions.slice(0, 8)
    return quickActions.filter(
      (a) => a.label.toLowerCase().includes(q) || a.keywords.toLowerCase().includes(q),
    )
  }, [query, quickActions])

  const recentDocs = React.useMemo(() => {
    let list = docs.filter((d) => !d.isTemplate)
    if (modeFilter !== "all") list = list.filter((d) => d.primaryMode === modeFilter)
    if (tagFilter) list = list.filter((d) => d.tags.includes(tagFilter))
    return list
      .slice()
      .sort((a, b) => new Date(b.updatedAt).getTime() - new Date(a.updatedAt).getTime())
      .slice(0, 8)
  }, [docs, modeFilter, tagFilter])

  const hasQuery = query.trim().length > 0

  type PaletteRow =
    | { type: "hit"; hit: SearchHit }
    | { type: "doc"; docId: string; title: string; icon: string | null; mode: DocMode; updatedAt: string; excerpt: string }
    | { type: "action"; action: QuickActionItem }

  const flatRows = React.useMemo<PaletteRow[]>(() => {
    const rows: PaletteRow[] = []
    if (hasQuery) {
      for (const hit of hits) rows.push({ type: "hit", hit })
    } else {
      for (const d of recentDocs) {
        rows.push({
          type: "doc",
          docId: d.id,
          title: d.title,
          icon: d.icon,
          mode: d.primaryMode,
          updatedAt: d.updatedAt,
          excerpt: d.excerpt,
        })
      }
    }
    for (const action of filteredActions) {
      rows.push({ type: "action", action })
    }
    return rows
  }, [hasQuery, hits, recentDocs, filteredActions])

  const executeRow = React.useCallback(
    (row: PaletteRow, openIn: "active" | "new-tab" | "split" | "peek" = "active") => {
      setQuickSearchOpen(false)
      if (row.type === "hit") {
        openDoc(row.hit.docId, {
          mode: row.hit.elementId ? "edgeless" : undefined,
          focusElementId: row.hit.elementId ?? null,
          openIn,
        })
      } else if (row.type === "doc") {
        openDoc(row.docId, { openIn })
      } else {
        void row.action.run()
      }
    },
    [openDoc, setQuickSearchOpen],
  )

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown") {
      e.preventDefault()
      setSelectedIndex((i) => (flatRows.length ? (i + 1) % flatRows.length : 0))
    } else if (e.key === "ArrowUp") {
      e.preventDefault()
      setSelectedIndex((i) => (flatRows.length ? (i - 1 + flatRows.length) % flatRows.length : 0))
    } else if (e.key === "Enter") {
      e.preventDefault()
      const row = flatRows[selectedIndex]
      if (row) {
        const openIn = e.metaKey || e.ctrlKey ? "new-tab" : e.altKey ? "peek" : "active"
        executeRow(row, openIn)
      }
    } else if (e.key === "Escape") {
      setQuickSearchOpen(false)
    }
  }

  let rowCursor = 0

  return (
    <Dialog open={quickSearchOpen} onOpenChange={setQuickSearchOpen}>
      <DialogContent
        stock="slip"
        tilt={false}
        showCloseButton={false}
        data-testid="command-palette"
        className="mt-[9dvh] mb-auto max-w-2xl gap-0 overflow-hidden p-0"
      >
        <DialogHeader className="sr-only">
          <DialogTitle>Quick Search &amp; Command Palette</DialogTitle>
          <DialogDescription>Search local documents via SQLite FTS5 or run workspace actions.</DialogDescription>
        </DialogHeader>

        {/* Search Input Bar */}
        <div className="flex items-center gap-2.5 border-b border-line-soft px-4 py-3">
          <Icon name="search" size={18} className="shrink-0 text-ink-soft" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onKeyDown}
            placeholder="Search docs, blocks, whiteboard notes, or type a command…"
            data-testid="command-palette-input"
            className="w-full bg-transparent font-hand text-base text-ink outline-none placeholder:text-placeholder"
          />
          {searching ? (
            <Icon name="loader-circle" size={16} className="animate-spin text-ink-muted" />
          ) : query ? (
            <button
              type="button"
              onClick={() => setQuery("")}
              className="rounded p-1 text-ink-muted hover:bg-hi-select hover:text-ink"
              aria-label="Clear search"
            >
              <Icon name="x" size={14} />
            </button>
          ) : (
            <Kbd>Esc</Kbd>
          )}
        </div>

        {/* Filter Chips Strip */}
        <div className="flex flex-wrap items-center gap-1.5 border-b border-line-soft/60 bg-paper-shade/40 px-4 py-2 text-xs">
          <span className="font-type text-ink-muted">Filter:</span>
          {(["all", "page", "edgeless"] as const).map((m) => (
            <button
              key={m}
              type="button"
              onClick={() => setModeFilter(m)}
              className={cn(
                "rounded px-2 py-0.5 font-hand font-bold transition-colors",
                modeFilter === m
                  ? "ll-swipe text-ink"
                  : "text-ink-muted hover:bg-paper-shade hover:text-ink",
              )}
            >
              {m === "all" ? "All Modes" : m === "page" ? "Pages" : "Whiteboards"}
            </button>
          ))}
          {tags.length > 0 && <span className="mx-1 text-line">|</span>}
          {tags.slice(0, 6).map((t) => {
            const active = tagFilter === t.name
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setTagFilter(active ? null : t.name)}
                className={cn(
                  "inline-flex items-center gap-1 rounded px-2 py-0.5 font-hand transition-colors",
                  active ? "ll-swipe font-bold text-ink" : "text-ink-muted hover:bg-paper-shade",
                )}
              >
                <span
                  className="inline-block size-2 rounded-full"
                  style={{ backgroundColor: t.color }}
                />
                <span>{t.name}</span>
              </button>
            )
          })}
        </div>

        {/* Results List */}
        <div className="max-h-[55dvh] overflow-y-auto p-2">
          {/* Document Hits / Recent Docs */}
          <div className="px-2 py-1 font-type text-xs tracking-wide text-ink-muted uppercase">
            {hasQuery ? `Documents (${hits.length})` : "Recent Documents"}
          </div>

          {hasQuery && hits.length === 0 && !searching && (
            <div className="flex flex-col items-center gap-1.5 px-4 py-5 text-center text-sm text-ink-muted">
              <Icon name="search" size={20} className="opacity-60" />
              <span>No matching documents for &ldquo;{query}&rdquo;</span>
              <button
                type="button"
                onClick={() => {
                  setQuickSearchOpen(false)
                  void createDoc({ title: query.trim(), mode: "page" })
                }}
                className="mt-1 inline-flex items-center gap-1.5 rounded px-2.5 py-1 font-bold text-link hover:ll-swipe"
              >
                <Icon name="file-plus" size={14} />
                <span>Create page &ldquo;{query.trim()}&rdquo;</span>
              </button>
            </div>
          )}

          {hasQuery
            ? hits.map((hit) => {
                const idx = rowCursor++
                const selected = idx === selectedIndex
                const segments = parseHighlightSnippet(hit.snippet)
                return (
                  <div
                    key={`${hit.docId}-${hit.blockId ?? hit.elementId ?? idx}`}
                    role="option"
                    aria-selected={selected}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => executeRow({ type: "hit", hit }, "active")}
                    className={cn(
                      "group flex cursor-pointer items-start justify-between gap-2 rounded px-3 py-2 transition-colors",
                      selected ? "ll-swipe" : "hover:bg-paper-shade/60",
                    )}
                  >
                    <div className="flex min-w-0 flex-1 items-start gap-2.5">
                      <DocIcon
                        icon={hit.icon}
                        fallback={hit.primaryMode === "edgeless" ? "frame" : "file-text"}
                        size={16}
                        className="mt-0.5 shrink-0 text-ink-soft"
                      />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <span className="truncate font-hand font-bold text-ink">
                            {hit.title || "Untitled"}
                          </span>
                          <Badge variant="outline" size="sm">
                            {hit.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                          </Badge>
                        </div>
                        {hit.snippet && (
                          <p className="mt-0.5 line-clamp-2 text-xs text-ink-soft">
                            {segments.map((seg, i) =>
                              seg.mark ? (
                                <mark key={i}>{seg.text}</mark>
                              ) : (
                                <React.Fragment key={i}>{seg.text}</React.Fragment>
                              ),
                            )}
                          </p>
                        )}
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                      <button
                        type="button"
                        title="Open in Center Peek"
                        onClick={(e) => {
                          e.stopPropagation()
                          executeRow({ type: "hit", hit }, "peek")
                        }}
                        className="rounded p-1 text-ink-soft hover:bg-paper hover:text-ink"
                      >
                        <Icon name="eye" size={14} />
                      </button>
                      <button
                        type="button"
                        title="Open in Split View"
                        onClick={(e) => {
                          e.stopPropagation()
                          executeRow({ type: "hit", hit }, "split")
                        }}
                        className="rounded p-1 text-ink-soft hover:bg-paper hover:text-ink"
                      >
                        <Icon name="layout-dashboard" size={14} />
                      </button>
                    </div>
                  </div>
                )
              })
            : recentDocs.map((d) => {
                const idx = rowCursor++
                const selected = idx === selectedIndex
                return (
                  <div
                    key={d.id}
                    role="option"
                    aria-selected={selected}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() =>
                      executeRow(
                        {
                          type: "doc",
                          docId: d.id,
                          title: d.title,
                          icon: d.icon,
                          mode: d.primaryMode,
                          updatedAt: d.updatedAt,
                          excerpt: d.excerpt,
                        },
                        "active",
                      )
                    }
                    className={cn(
                      "group flex cursor-pointer items-center justify-between gap-2 rounded px-3 py-2 transition-colors",
                      selected ? "ll-swipe" : "hover:bg-paper-shade/60",
                    )}
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-2.5">
                      <DocIcon
                        icon={d.icon}
                        fallback={d.primaryMode === "edgeless" ? "frame" : "file-text"}
                        size={16}
                        className="shrink-0 text-ink-soft"
                      />
                      <span className="truncate font-hand font-bold text-ink">
                        {d.title || "Untitled"}
                      </span>
                      <span className="shrink-0 text-xs text-ink-muted">
                        {d.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                      </span>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      <span className="text-xs text-ink-muted">{formatRelativeDate(d.updatedAt)}</span>
                      <button
                        type="button"
                        title="Center Peek"
                        onClick={(e) => {
                          e.stopPropagation()
                          setQuickSearchOpen(false)
                          openDoc(d.id, { openIn: "peek" })
                        }}
                        className="rounded p-1 text-ink-muted opacity-0 hover:bg-paper hover:text-ink group-hover:opacity-100"
                      >
                        <Icon name="eye" size={14} />
                      </button>
                      <button
                        type="button"
                        title="Open in Split View"
                        onClick={(e) => {
                          e.stopPropagation()
                          setQuickSearchOpen(false)
                          openDoc(d.id, { openIn: "split" })
                        }}
                        className="rounded p-1 text-ink-muted opacity-0 hover:bg-paper hover:text-ink group-hover:opacity-100"
                      >
                        <Icon name="layout-dashboard" size={14} />
                      </button>
                    </div>
                  </div>
                )
              })}

          {/* Quick Actions */}
          {filteredActions.length > 0 && (
            <>
              <div className="mt-2 border-t border-line-soft/60 px-2 pt-2.5 pb-1 font-type text-xs tracking-wide text-ink-muted uppercase">
                Quick Actions
              </div>
              {filteredActions.map((action) => {
                const idx = rowCursor++
                const selected = idx === selectedIndex
                return (
                  <div
                    key={action.id}
                    role="option"
                    aria-selected={selected}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => executeRow({ type: "action", action })}
                    className={cn(
                      "flex cursor-pointer items-center justify-between gap-2 rounded px-3 py-2 transition-colors",
                      selected ? "ll-swipe" : "hover:bg-paper-shade/60",
                    )}
                  >
                    <div className="flex items-center gap-2.5">
                      <Icon name={action.icon} size={16} className="text-ink-you" />
                      <span className="font-hand text-sm font-bold text-ink">{action.label}</span>
                    </div>
                    {action.hint && <Kbd>{action.hint}</Kbd>}
                  </div>
                )
              })}
            </>
          )}
        </div>

        {/* Footer hints */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line-soft bg-paper-shade/50 px-4 py-2 text-xs text-ink-muted">
          <div className="flex items-center gap-3">
            <span className="inline-flex items-center gap-1">
              <Kbd>↑</Kbd>
              <Kbd>↓</Kbd> Navigate
            </span>
            <span className="inline-flex items-center gap-1">
              <Kbd>↵</Kbd> Open
            </span>
            <span className="inline-flex items-center gap-1">
              <Kbd>Alt</Kbd>+<Kbd>↵</Kbd> Peek
            </span>
          </div>
          <span className="font-type">Local SQLite FTS5 • 100% Offline</span>
        </div>
      </DialogContent>
    </Dialog>
  )
}
