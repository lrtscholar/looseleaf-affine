import * as React from "react"
import { toast } from "sonner"

import { isTauriRuntime, rpcExpect } from "@/api/client"
import type {
  BacklinkItem,
  Collection,
  CollectionRule,
  CustomPropertyDef,
  DatabaseId,
  DatabaseModel,
  Doc,
  DocId,
  DocMeta,
  DocMode,
  DocSnapshotMeta,
  DocSummary,
  ExportFormat,
  FavoriteItem,
  FavoriteTarget,
  FolderNode,
  GroupByParams,
  LocalComment,
  OrderByParams,
  Tag,
  Theme,
  Workspace,
  WorkspaceId,
  WorkspaceMeta,
  WorkspaceSettings,
} from "@/api/types"
import {
  downloadBase64File,
  downloadTextFile,
  extractDatabaseIds,
  todayIsoDate,
} from "@/store/iconSafety"

export type ViewTarget =
  | { kind: "doc"; docId: DocId; modeOverride?: DocMode; focusElementId?: string | null }
  | { kind: "all-docs"; initialFilterTagId?: string | null; initialFolderId?: string | null }
  | { kind: "journals" }
  | { kind: "graph" }
  | { kind: "templates" }
  | { kind: "trash" }
  | { kind: "collection"; collectionId: string }
  | { kind: "tags"; tagId?: string | null }
  | { kind: "folder"; folderId: string }

export interface WorkbenchTab {
  id: string
  target: ViewTarget
  history: ViewTarget[]
  historyIndex: number
}

export interface SplitPaneState {
  open: boolean
  target: ViewTarget | null
  history: ViewTarget[]
  historyIndex: number
}

export interface DocBundleEntry {
  doc: Doc
  databases: Record<DatabaseId, DatabaseModel>
  backlinks: BacklinkItem[]
  canUndo: boolean
  canRedo: boolean
  loading: boolean
}

export type InspectorTab = "info" | "outline" | "frames" | "links" | "comments"
export type SettingsTab = "appearance" | "editor" | "templates" | "workspace" | "shortcuts" | "ai"

export interface OpenDocOptions {
  mode?: DocMode
  openIn?: "active" | "new-tab" | "split" | "peek"
  focusElementId?: string | null
}

function makeTabId(): string {
  return `tab-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`
}

function sameViewTarget(a: ViewTarget, b: ViewTarget): boolean {
  if (a.kind !== b.kind) return false
  switch (a.kind) {
    case "doc":
      return b.kind === "doc" && a.docId === b.docId
    case "collection":
      return b.kind === "collection" && a.collectionId === b.collectionId
    case "folder":
      return b.kind === "folder" && a.folderId === b.folderId
    case "tags":
      return b.kind === "tags" && (a.tagId ?? null) === (b.tagId ?? null)
    case "all-docs":
      return b.kind === "all-docs"
    default:
      return true
  }
}

function docToSummaryUpdate(doc: Doc, existing?: DocSummary): DocSummary {
  const words = Object.values(doc.blocks)
    .map((b) => b.content.map((s) => s.text).join(" "))
    .join(" ")
    .trim()
  const wordCount = words ? words.split(/\s+/).length : 0
  const excerpt = words.slice(0, 140)
  return {
    id: doc.id,
    workspaceId: doc.workspaceId,
    title: doc.meta.title,
    icon: doc.meta.icon,
    primaryMode: doc.meta.primaryMode,
    tags: doc.meta.tags,
    folderId: doc.meta.folderId,
    favorite: doc.meta.favorite,
    isTemplate: doc.meta.isTemplate,
    isJournal: doc.meta.isJournal,
    journalDate: doc.meta.journalDate,
    trashed: doc.meta.trashed,
    trashedAt: doc.meta.trashedAt,
    excerpt: excerpt || existing?.excerpt || "",
    wordCount,
    blockCount: Object.keys(doc.blocks).length,
    elementCount: Object.keys(doc.elements).length,
    createdAt: doc.meta.createdAt,
    updatedAt: doc.meta.updatedAt,
  }
}

function isEditableElement(el: EventTarget | null): boolean {
  if (!(el instanceof HTMLElement)) return false
  const tag = el.tagName
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true
  if (el.isContentEditable) return true
  return !!el.closest("[contenteditable='true']")
}

const LAST_WORKSPACE_KEY = "la:last-workspace-id"

export interface WorkspaceContextValue {
  // Data
  workspaces: Workspace[]
  activeWorkspaceId: WorkspaceId | null
  activeWorkspace: Workspace | null
  docs: DocSummary[]
  trashedDocs: DocSummary[]
  templates: DocSummary[]
  collections: Collection[]
  tags: Tag[]
  folders: FolderNode[]
  favorites: FavoriteItem[]
  docBundles: Record<DocId, DocBundleEntry>
  loading: boolean
  error: string | null

  // Workbench Layout & Navigation
  tabs: WorkbenchTab[]
  activeTabId: string
  activeTab: WorkbenchTab | null
  activeDocId: DocId | null
  activeDocBundle: DocBundleEntry | null
  activeDocMode: DocMode
  splitPane: SplitPaneState
  peekDocId: DocId | null
  sidebarOpen: boolean
  setSidebarOpen: React.Dispatch<React.SetStateAction<boolean>>
  mobileDrawerOpen: boolean
  setMobileDrawerOpen: React.Dispatch<React.SetStateAction<boolean>>
  inspectorOpen: boolean
  setInspectorOpen: React.Dispatch<React.SetStateAction<boolean>>
  inspectorTab: InspectorTab
  setInspectorTab: React.Dispatch<React.SetStateAction<InspectorTab>>
  aiCopilotOpen: boolean
  setAiCopilotOpen: React.Dispatch<React.SetStateAction<boolean>>
  toggleAiCopilot: () => void
  quickSearchOpen: boolean
  setQuickSearchOpen: React.Dispatch<React.SetStateAction<boolean>>
  settingsOpen: boolean
  setSettingsOpen: React.Dispatch<React.SetStateAction<boolean>>
  settingsInitialTab: SettingsTab
  openSettings: (tab?: SettingsTab) => void
  importExportOpen: boolean
  setImportExportOpen: React.Dispatch<React.SetStateAction<boolean>>
  importExportMode: "import" | "export"
  openImportExport: (mode: "import" | "export") => void
  newDocPromptOpen: boolean
  setNewDocPromptOpen: React.Dispatch<React.SetStateAction<boolean>>
  aboutOpen: boolean
  setAboutOpen: React.Dispatch<React.SetStateAction<boolean>>
  presentationRequest: number
  requestPresentation: () => void
  scrollToBlockRef: React.MutableRefObject<((blockId: string) => void) | null>
  scrollToBlock: (blockId: string) => void

  // Tab & Pane actions
  activateTab: (tabId: string) => void
  closeTab: (tabId: string) => void
  openView: (target: ViewTarget, opts?: { newTab?: boolean; inSplit?: boolean }) => void
  openDoc: (docId: DocId, opts?: OpenDocOptions) => void
  goBack: (pane?: "primary" | "split") => void
  goForward: (pane?: "primary" | "split") => void
  canGoBack: (pane?: "primary" | "split") => boolean
  canGoForward: (pane?: "primary" | "split") => boolean
  toggleSplitView: () => void
  openInSplitView: (target: ViewTarget) => void
  closeSplitView: () => void
  openPeek: (docId: DocId) => void
  closePeek: () => void

  // Workspace mutations
  refreshWorkspace: () => Promise<void>
  selectWorkspace: (workspaceId: WorkspaceId) => Promise<void>
  createWorkspace: (name: string, description?: string) => Promise<Workspace | null>
  updateWorkspaceMeta: (meta: WorkspaceMeta) => Promise<Workspace | null>
  deleteWorkspace: (workspaceId: WorkspaceId) => Promise<boolean>
  updateSettings: (patch: Partial<WorkspaceSettings>) => Promise<Workspace | null>
  setTheme: (theme: Theme) => Promise<void>
  upsertCustomPropertyDef: (def: CustomPropertyDef) => Promise<Workspace | null>
  deleteCustomPropertyDef: (propertyId: string) => Promise<Workspace | null>

  // Doc mutations
  loadDocBundle: (docId: DocId, opts?: { force?: boolean }) => Promise<DocBundleEntry | null>
  onDocMutated: (doc: Doc, databases?: Record<string, DatabaseModel>) => void
  createDoc: (opts?: {
    title?: string | null
    mode?: DocMode | null
    folderId?: string | null
    templateId?: DocId | null
    tags?: string[]
    isTemplate?: boolean
    openIn?: OpenDocOptions["openIn"]
  }) => Promise<Doc | null>
  triggerNewDoc: (folderId?: string | null) => Promise<void>
  createLinkedDoc: (title: string) => Promise<Doc>
  updateDocMeta: (docId: DocId, patch: Partial<DocMeta>) => Promise<Doc | null>
  setDocMode: (docId: DocId, mode: DocMode) => Promise<void>
  toggleActiveDocMode: () => Promise<void>
  duplicateDoc: (docId: DocId) => Promise<Doc | null>
  saveDocAsTemplate: (docId: DocId, title?: string) => Promise<Doc | null>
  trashDoc: (docId: DocId) => Promise<void>
  restoreDoc: (docId: DocId) => Promise<void>
  deleteDocPermanently: (docId: DocId) => Promise<void>
  emptyTrash: () => Promise<void>
  undoDoc: (docId: DocId) => Promise<void>
  redoDoc: (docId: DocId) => Promise<void>
  openJournalForDate: (date: string) => Promise<Doc | null>
  openTodayJournal: () => Promise<Doc | null>

  // Export helpers
  exportDocFile: (docId: DocId, format: ExportFormat) => Promise<void>
  exportWorkspaceArchive: () => Promise<void>

  // Organization mutations
  upsertCollection: (collection: Collection) => Promise<Collection | null>
  deleteCollection: (collectionId: string) => Promise<void>
  saveFiltersAsCollection: (params: {
    name: string
    rules: CollectionRule[]
    matchAll: boolean
    groupBy?: GroupByParams | null
    orderBy?: OrderByParams | null
    allowList?: DocId[]
  }) => Promise<Collection | null>
  upsertTag: (tag: { id?: string; name: string; color: string }) => Promise<Tag | null>
  deleteTag: (tagId: string) => Promise<void>
  upsertFolder: (folder: {
    id?: string
    parentId?: string | null
    name: string
    icon?: string | null
    order?: number
  }) => Promise<FolderNode | null>
  deleteFolder: (folderId: string) => Promise<void>
  moveDocToFolder: (docId: DocId, folderId: string | null) => Promise<void>
  toggleFavorite: (target: FavoriteTarget) => Promise<void>
  removeFavorite: (favoriteId: string) => Promise<void>
  reorderFavorite: (favoriteId: string, direction: "up" | "down") => Promise<void>

  // Comments & Snapshots
  addComment: (docId: DocId, body: string, opts?: { blockId?: string | null; anchorQuote?: string | null; author?: string }) => Promise<LocalComment | null>
  replyComment: (docId: DocId, commentId: string, body: string, author?: string) => Promise<LocalComment | null>
  resolveComment: (docId: DocId, commentId: string, resolved: boolean) => Promise<LocalComment | null>
  deleteComment: (docId: DocId, commentId: string) => Promise<void>
  createSnapshot: (docId: DocId, label?: string) => Promise<DocSnapshotMeta | null>
  listSnapshots: (docId: DocId) => Promise<DocSnapshotMeta[]>
  restoreSnapshot: (docId: DocId, snapshotId: string) => Promise<Doc | null>
}

const WorkspaceContext = React.createContext<WorkspaceContextValue | null>(null)

export function useWorkspace(): WorkspaceContextValue {
  const ctx = React.useContext(WorkspaceContext)
  if (!ctx) {
    throw new Error("useWorkspace must be used inside <WorkspaceProvider>")
  }
  return ctx
}

export function WorkspaceProvider({ children }: { children: React.ReactNode }): React.JSX.Element {
  const [workspaces, setWorkspaces] = React.useState<Workspace[]>([])
  const [activeWorkspaceId, setActiveWorkspaceId] = React.useState<WorkspaceId | null>(null)
  const [allDocsRaw, setAllDocsRaw] = React.useState<DocSummary[]>([])
  const [collections, setCollections] = React.useState<Collection[]>([])
  const [tags, setTags] = React.useState<Tag[]>([])
  const [folders, setFolders] = React.useState<FolderNode[]>([])
  const [favorites, setFavorites] = React.useState<FavoriteItem[]>([])
  const [docBundles, setDocBundles] = React.useState<Record<DocId, DocBundleEntry>>({})
  const [loading, setLoading] = React.useState<boolean>(true)
  const [error, setError] = React.useState<string | null>(null)

  const initialTabRef = React.useRef<WorkbenchTab>({
    id: "tab-initial",
    target: { kind: "all-docs" },
    history: [{ kind: "all-docs" }],
    historyIndex: 0,
  })
  const [tabs, setTabs] = React.useState<WorkbenchTab[]>([initialTabRef.current])
  const [activeTabId, setActiveTabId] = React.useState<string>("tab-initial")
  const [splitPane, setSplitPane] = React.useState<SplitPaneState>({
    open: false,
    target: null,
    history: [],
    historyIndex: -1,
  })
  const [peekDocId, setPeekDocId] = React.useState<DocId | null>(null)

  const [sidebarOpen, setSidebarOpen] = React.useState<boolean>(true)
  const [mobileDrawerOpen, setMobileDrawerOpen] = React.useState<boolean>(false)
  const [inspectorOpen, setInspectorOpen] = React.useState<boolean>(false)
  const [inspectorTab, setInspectorTab] = React.useState<InspectorTab>("info")
  const [aiCopilotOpen, setAiCopilotOpen] = React.useState<boolean>(false)
  const toggleAiCopilot = React.useCallback(() => setAiCopilotOpen((v) => !v), [])
  const [quickSearchOpen, setQuickSearchOpen] = React.useState<boolean>(false)
  const [settingsOpen, setSettingsOpen] = React.useState<boolean>(false)
  const [settingsInitialTab, setSettingsInitialTab] = React.useState<SettingsTab>("appearance")
  const [importExportOpen, setImportExportOpen] = React.useState<boolean>(false)
  const [importExportMode, setImportExportMode] = React.useState<"import" | "export">("import")
  const [newDocPromptOpen, setNewDocPromptOpen] = React.useState<boolean>(false)
  const [aboutOpen, setAboutOpen] = React.useState<boolean>(false)
  const [presentationRequest, setPresentationRequest] = React.useState<number>(0)

  const scrollToBlockRef = React.useRef<((blockId: string) => void) | null>(null)
  const inflightDocLoads = React.useRef<Map<DocId, Promise<DocBundleEntry | null>>>(new Map())
  const pendingFolderForNewDocRef = React.useRef<string | null>(null)

  const activeWorkspace = React.useMemo(
    () => workspaces.find((w) => w.id === activeWorkspaceId) ?? null,
    [workspaces, activeWorkspaceId],
  )

  const docs = React.useMemo(() => allDocsRaw.filter((d) => !d.trashed), [allDocsRaw])
  const trashedDocs = React.useMemo(() => allDocsRaw.filter((d) => d.trashed), [allDocsRaw])
  const templates = React.useMemo(() => docs.filter((d) => d.isTemplate), [docs])

  const activeTab = React.useMemo(
    () => tabs.find((t) => t.id === activeTabId) ?? tabs[0] ?? null,
    [tabs, activeTabId],
  )

  const activeDocId = activeTab?.target.kind === "doc" ? activeTab.target.docId : null
  const activeDocBundle = activeDocId ? (docBundles[activeDocId] ?? null) : null
  const activeDocMode: DocMode =
    activeTab?.target.kind === "doc"
      ? (activeTab.target.modeOverride ?? activeDocBundle?.doc.meta.primaryMode ?? "page")
      : "page"

  // Apply Looseleaf theme, density, and reduced motion onto <html>
  React.useEffect(() => {
    const root = document.documentElement
    const settings = activeWorkspace?.settings
    const theme: Theme = settings?.theme ?? "lightDesk"
    const density = settings?.density ?? "comfortable"
    const reducedMotion = settings?.reducedMotion ?? "system"

    root.classList.toggle("dark", theme === "darkChalkboard")
    if (theme === "forest" || theme === "zine") {
      root.setAttribute("data-theme", theme)
    } else {
      root.removeAttribute("data-theme")
    }

    root.setAttribute("data-density", density)

    if (reducedMotion === "reduce") {
      root.setAttribute("data-motion", "reduced")
    } else {
      root.removeAttribute("data-motion")
    }
  }, [
    activeWorkspace?.settings.theme,
    activeWorkspace?.settings.density,
    activeWorkspace?.settings.reducedMotion,
  ])

  const loadDocBundle = React.useCallback(
    async (docId: DocId, opts?: { force?: boolean }): Promise<DocBundleEntry | null> => {
      if (!activeWorkspaceId) return null
      if (!opts?.force) {
        const pending = inflightDocLoads.current.get(docId)
        if (pending) return pending
      }

      const promise = (async () => {
        try {
          const docRes = await rpcExpect(
            { op: "getDoc", params: { workspaceId: activeWorkspaceId, docId } },
            "doc",
          )
          const doc = docRes.value
          const dbIds = extractDatabaseIds(doc)

          const [dbResults, backlinksRes] = await Promise.all([
            Promise.all(
              dbIds.map(async (databaseId) => {
                try {
                  const res = await rpcExpect(
                    { op: "getDatabase", params: { workspaceId: activeWorkspaceId, databaseId } },
                    "database",
                  )
                  return res.value
                } catch {
                  return null
                }
              }),
            ),
            rpcExpect(
              { op: "getBacklinks", params: { workspaceId: activeWorkspaceId, docId } },
              "backlinks",
            ).catch(() => ({ kind: "backlinks" as const, value: [] as BacklinkItem[] })),
          ])

          const databases: Record<DatabaseId, DatabaseModel> = {}
          for (const db of dbResults) {
            if (db) databases[db.id] = db
          }

          let finalEntry: DocBundleEntry | null = null
          setDocBundles((prev) => {
            const existing = prev[docId]
            const entry: DocBundleEntry = {
              doc,
              databases,
              backlinks: backlinksRes.value,
              canUndo: existing ? existing.canUndo : false,
              canRedo: existing ? existing.canRedo : false,
              loading: false,
            }
            finalEntry = entry
            return { ...prev, [docId]: entry }
          })

          // Keep doc summary in sync
          setAllDocsRaw((prev) => {
            const idx = prev.findIndex((d) => d.id === doc.id)
            const summary = docToSummaryUpdate(doc, idx >= 0 ? prev[idx] : undefined)
            if (idx < 0) return [summary, ...prev]
            const next = prev.slice()
            next[idx] = summary
            return next
          })

          return finalEntry
        } catch (err) {
          console.error("Failed to load doc bundle", err)
          return null
        } finally {
          inflightDocLoads.current.delete(docId)
        }
      })()

      inflightDocLoads.current.set(docId, promise)
      return promise
    },
    [activeWorkspaceId],
  )

  const loadWorkspaceData = React.useCallback(
    async (workspaceId: WorkspaceId, opts?: { selectInitialDoc?: boolean }) => {
      const [docsRes, colsRes, tagsRes, foldersRes, favsRes, wsRes] = await Promise.all([
        rpcExpect(
          { op: "listDocs", params: { workspaceId, includeTrashed: true } },
          "docs",
        ),
        rpcExpect({ op: "listCollections", params: { workspaceId } }, "collections"),
        rpcExpect({ op: "listTags", params: { workspaceId } }, "tags"),
        rpcExpect({ op: "listFolders", params: { workspaceId } }, "folders"),
        rpcExpect({ op: "listFavorites", params: { workspaceId } }, "favorites"),
        rpcExpect({ op: "getWorkspace", params: { workspaceId } }, "workspace"),
      ])

      setWorkspaces((prev) =>
        prev.some((w) => w.id === wsRes.value.id)
          ? prev.map((w) => (w.id === wsRes.value.id ? wsRes.value : w))
          : [...prev, wsRes.value],
      )
      setAllDocsRaw(docsRes.value)
      setCollections(colsRes.value)
      setTags(tagsRes.value)
      setFolders(foldersRes.value)
      setFavorites(favsRes.value.slice().sort((a, b) => a.order - b.order))

      if (opts?.selectInitialDoc) {
        const nonTrashed = docsRes.value.filter((d) => !d.trashed && !d.isTemplate)
        const welcome =
          nonTrashed.find((d) => d.title.toLowerCase().includes("welcome")) ?? nonTrashed[0]
        const target: ViewTarget = welcome
          ? { kind: "doc", docId: welcome.id }
          : { kind: "all-docs" }
        const firstTab: WorkbenchTab = {
          id: makeTabId(),
          target,
          history: [target],
          historyIndex: 0,
        }
        setTabs([firstTab])
        setActiveTabId(firstTab.id)
        setSplitPane({ open: false, target: null, history: [], historyIndex: -1 })
        setPeekDocId(null)
      }
    },
    [],
  )

  // Initial bootstrap: list workspaces and auto-select active workspace
  React.useEffect(() => {
    let cancelled = false
    async function init() {
      setLoading(true)
      setError(null)
      try {
        const wsListRes = await rpcExpect({ op: "listWorkspaces" }, "workspaces")
        let list = wsListRes.value
        if (list.length === 0) {
          const created = await rpcExpect(
            {
              op: "createWorkspace",
              params: { name: "My Looseleaf Studio", icon: "sparkles", description: "Local-first studio" },
            },
            "workspace",
          )
          list = [created.value]
        }
        if (cancelled) return
        setWorkspaces(list)
        let savedId: string | null = null
        try {
          savedId = localStorage.getItem(LAST_WORKSPACE_KEY)
        } catch {
          // ignore storage restrictions
        }
        const chosen = list.find((w) => w.id === savedId) ?? list[0]
        setActiveWorkspaceId(chosen.id)
        await loadWorkspaceData(chosen.id, { selectInitialDoc: true })
      } catch (err) {
        if (!cancelled) {
          const msg = err instanceof Error ? err.message : "Failed to connect to local Looseleaf engine"
          setError(msg)
          toast.error(msg)
        }
      } finally {
        if (!cancelled) setLoading(false)
      }
    }
    void init()
    return () => {
      cancelled = true
    }
  }, [loadWorkspaceData])

  // Ensure active primary doc, split doc, and peek doc bundles are loaded whenever their IDs change
  const splitDocId = splitPane.open && splitPane.target?.kind === "doc" ? splitPane.target.docId : null

  React.useEffect(() => {
    if (!activeWorkspaceId) return
    const idsToLoad = new Set<DocId>()
    if (activeDocId && !docBundles[activeDocId]) idsToLoad.add(activeDocId)
    if (splitDocId && !docBundles[splitDocId]) idsToLoad.add(splitDocId)
    if (peekDocId && !docBundles[peekDocId]) idsToLoad.add(peekDocId)
    for (const id of idsToLoad) {
      void loadDocBundle(id)
    }
  }, [activeWorkspaceId, activeDocId, splitDocId, peekDocId, docBundles, loadDocBundle])

  const refreshWorkspace = React.useCallback(async () => {
    if (!activeWorkspaceId) return
    await loadWorkspaceData(activeWorkspaceId)
    if (activeDocId) {
      await loadDocBundle(activeDocId, { force: true })
    }
  }, [activeWorkspaceId, activeDocId, loadWorkspaceData, loadDocBundle])

  // --- Navigation & Tab Operations ---
  const pushTargetToTab = React.useCallback((tabId: string, target: ViewTarget) => {
    setTabs((prev) =>
      prev.map((tab) => {
        if (tab.id !== tabId) return tab
        const isSame = sameViewTarget(tab.target, target)
        if (isSame) {
          const updatedHistory = tab.history.slice()
          updatedHistory[tab.historyIndex] = target
          return { ...tab, target, history: updatedHistory }
        }
        const nextHistory = [...tab.history.slice(0, tab.historyIndex + 1), target].slice(-50)
        return {
          ...tab,
          target,
          history: nextHistory,
          historyIndex: nextHistory.length - 1,
        }
      }),
    )
  }, [])

  const openInSplitView = React.useCallback((target: ViewTarget) => {
    setSplitPane((prev) => {
      if (prev.target && sameViewTarget(prev.target, target)) {
        const nextHistory = prev.history.slice()
        if (prev.historyIndex >= 0) nextHistory[prev.historyIndex] = target
        return { open: true, target, history: nextHistory, historyIndex: prev.historyIndex }
      }
      const nextHistory =
        prev.historyIndex >= 0
          ? [...prev.history.slice(0, prev.historyIndex + 1), target].slice(-50)
          : [target]
      return {
        open: true,
        target,
        history: nextHistory,
        historyIndex: nextHistory.length - 1,
      }
    })
  }, [])

  const openView = React.useCallback(
    (target: ViewTarget, opts?: { newTab?: boolean; inSplit?: boolean }) => {
      setMobileDrawerOpen(false)
      if (opts?.inSplit) {
        openInSplitView(target)
        return
      }
      if (opts?.newTab) {
        const newTab: WorkbenchTab = {
          id: makeTabId(),
          target,
          history: [target],
          historyIndex: 0,
        }
        setTabs((prev) => [...prev, newTab])
        setActiveTabId(newTab.id)
        return
      }
      setTabs((prev) => {
        const current = prev.find((t) => t.id === activeTabId) ?? prev[0]
        if (!current) {
          const fresh: WorkbenchTab = {
            id: makeTabId(),
            target,
            history: [target],
            historyIndex: 0,
          }
          setActiveTabId(fresh.id)
          return [fresh]
        }
        return prev.map((tab) => {
          if (tab.id !== current.id) return tab
          if (sameViewTarget(tab.target, target)) {
            const nextHistory = tab.history.slice()
            nextHistory[tab.historyIndex] = target
            return { ...tab, target, history: nextHistory }
          }
          const nextHistory = [...tab.history.slice(0, tab.historyIndex + 1), target].slice(-50)
          return {
            ...tab,
            target,
            history: nextHistory,
            historyIndex: nextHistory.length - 1,
          }
        })
      })
    },
    [activeTabId, openInSplitView],
  )

  const openDoc = React.useCallback(
    (docId: DocId, opts?: OpenDocOptions) => {
      setMobileDrawerOpen(false)
      const target: ViewTarget = {
        kind: "doc",
        docId,
        modeOverride: opts?.mode,
        focusElementId: opts?.focusElementId ?? null,
      }
      if (opts?.openIn === "peek") {
        setPeekDocId(docId)
        void loadDocBundle(docId)
        return
      }
      if (opts?.openIn === "split") {
        openInSplitView(target)
        void loadDocBundle(docId)
        return
      }
      if (opts?.openIn === "new-tab") {
        // If already open in a tab, reuse or open fresh tab
        const newTab: WorkbenchTab = {
          id: makeTabId(),
          target,
          history: [target],
          historyIndex: 0,
        }
        setTabs((prev) => [...prev, newTab])
        setActiveTabId(newTab.id)
        void loadDocBundle(docId)
        return
      }
      pushTargetToTab(activeTabId, target)
      void loadDocBundle(docId)
    },
    [activeTabId, loadDocBundle, openInSplitView, pushTargetToTab],
  )

  const activateTab = React.useCallback((tabId: string) => {
    setActiveTabId(tabId)
  }, [])

  const closeTab = React.useCallback(
    (tabId: string) => {
      setTabs((prev) => {
        if (prev.length <= 1) {
          const fallback: WorkbenchTab = {
            id: prev[0]?.id ?? makeTabId(),
            target: { kind: "all-docs" },
            history: [{ kind: "all-docs" }],
            historyIndex: 0,
          }
          setActiveTabId(fallback.id)
          return [fallback]
        }
        const idx = prev.findIndex((t) => t.id === tabId)
        const next = prev.filter((t) => t.id !== tabId)
        if (tabId === activeTabId) {
          const neighbor = next[Math.max(0, idx - 1)] ?? next[0]
          if (neighbor) setActiveTabId(neighbor.id)
        }
        return next
      })
    },
    [activeTabId],
  )

  const canGoBack = React.useCallback(
    (pane: "primary" | "split" = "primary"): boolean => {
      if (pane === "split") return splitPane.historyIndex > 0
      return (activeTab?.historyIndex ?? 0) > 0
    },
    [activeTab, splitPane.historyIndex],
  )

  const canGoForward = React.useCallback(
    (pane: "primary" | "split" = "primary"): boolean => {
      if (pane === "split") {
        return splitPane.historyIndex >= 0 && splitPane.historyIndex < splitPane.history.length - 1
      }
      if (!activeTab) return false
      return activeTab.historyIndex < activeTab.history.length - 1
    },
    [activeTab, splitPane.history.length, splitPane.historyIndex],
  )

  const goBack = React.useCallback(
    (pane: "primary" | "split" = "primary") => {
      if (pane === "split") {
        setSplitPane((prev) => {
          if (prev.historyIndex <= 0) return prev
          const idx = prev.historyIndex - 1
          return { ...prev, historyIndex: idx, target: prev.history[idx] ?? prev.target }
        })
        return
      }
      setTabs((prev) =>
        prev.map((tab) => {
          if (tab.id !== activeTabId || tab.historyIndex <= 0) return tab
          const idx = tab.historyIndex - 1
          return { ...tab, historyIndex: idx, target: tab.history[idx] ?? tab.target }
        }),
      )
    },
    [activeTabId],
  )

  const goForward = React.useCallback(
    (pane: "primary" | "split" = "primary") => {
      if (pane === "split") {
        setSplitPane((prev) => {
          if (prev.historyIndex < 0 || prev.historyIndex >= prev.history.length - 1) return prev
          const idx = prev.historyIndex + 1
          return { ...prev, historyIndex: idx, target: prev.history[idx] ?? prev.target }
        })
        return
      }
      setTabs((prev) =>
        prev.map((tab) => {
          if (tab.id !== activeTabId || tab.historyIndex >= tab.history.length - 1) return tab
          const idx = tab.historyIndex + 1
          return { ...tab, historyIndex: idx, target: tab.history[idx] ?? tab.target }
        }),
      )
    },
    [activeTabId],
  )

  const toggleSplitView = React.useCallback(() => {
    setSplitPane((prev) => {
      if (prev.open) {
        return { ...prev, open: false }
      }
      const otherDoc = docs.find((d) => d.id !== activeDocId && !d.isTemplate)
      const fallbackTarget: ViewTarget = prev.target
        ? prev.target
        : otherDoc
          ? { kind: "doc", docId: otherDoc.id }
          : { kind: "all-docs" }
      return {
        open: true,
        target: fallbackTarget,
        history: prev.history.length > 0 ? prev.history : [fallbackTarget],
        historyIndex: prev.historyIndex >= 0 ? prev.historyIndex : 0,
      }
    })
  }, [activeDocId, docs])

  const closeSplitView = React.useCallback(() => {
    setSplitPane((prev) => ({ ...prev, open: false }))
  }, [])

  const openPeek = React.useCallback(
    (docId: DocId) => {
      setPeekDocId(docId)
      void loadDocBundle(docId)
    },
    [loadDocBundle],
  )

  const closePeek = React.useCallback(() => {
    setPeekDocId(null)
  }, [])

  const openSettings = React.useCallback((tab: SettingsTab = "appearance") => {
    setSettingsInitialTab(tab)
    setSettingsOpen(true)
  }, [])

  const openImportExport = React.useCallback((mode: "import" | "export") => {
    setImportExportMode(mode)
    setImportExportOpen(true)
  }, [])

  const requestPresentation = React.useCallback(() => {
    setPresentationRequest((n) => n + 1)
  }, [])

  const scrollToBlock = React.useCallback((blockId: string) => {
    if (scrollToBlockRef.current) {
      scrollToBlockRef.current(blockId)
      return
    }
    const el = document.querySelector(`[data-testid="block-item-${blockId}"]`)
    if (el instanceof HTMLElement) {
      el.scrollIntoView({ behavior: "smooth", block: "center" })
    }
  }, [])

  // --- Workspace RPC Mutations ---
  const selectWorkspace = React.useCallback(
    async (workspaceId: WorkspaceId) => {
      setActiveWorkspaceId(workspaceId)
      setDocBundles({})
      try {
        localStorage.setItem(LAST_WORKSPACE_KEY, workspaceId)
      } catch {
        // ignore
      }
      await loadWorkspaceData(workspaceId, { selectInitialDoc: true })
    },
    [loadWorkspaceData],
  )

  const createWorkspace = React.useCallback(
    async (name: string, description = ""): Promise<Workspace | null> => {
      try {
        const res = await rpcExpect(
          { op: "createWorkspace", params: { name: name.trim(), icon: "sparkles", description } },
          "workspace",
        )
        setWorkspaces((prev) => [...prev, res.value])
        await selectWorkspace(res.value.id)
        toast.success(`Created workspace "${res.value.meta.name}"`)
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to create workspace")
        return null
      }
    },
    [selectWorkspace],
  )

  const updateWorkspaceMeta = React.useCallback(
    async (meta: WorkspaceMeta): Promise<Workspace | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "updateWorkspaceMeta", params: { workspaceId: activeWorkspaceId, meta } },
          "workspace",
        )
        setWorkspaces((prev) => prev.map((w) => (w.id === res.value.id ? res.value : w)))
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to update workspace")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const deleteWorkspace = React.useCallback(
    async (workspaceId: WorkspaceId): Promise<boolean> => {
      if (workspaces.length <= 1) {
        toast.error("Cannot delete the last remaining workspace")
        return false
      }
      try {
        await rpcExpect({ op: "deleteWorkspace", params: { workspaceId } }, "ack")
        const remaining = workspaces.filter((w) => w.id !== workspaceId)
        setWorkspaces(remaining)
        if (workspaceId === activeWorkspaceId && remaining[0]) {
          await selectWorkspace(remaining[0].id)
        }
        toast.success("Workspace deleted")
        return true
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete workspace")
        return false
      }
    },
    [activeWorkspaceId, selectWorkspace, workspaces],
  )

  const updateSettings = React.useCallback(
    async (patch: Partial<WorkspaceSettings>): Promise<Workspace | null> => {
      if (!activeWorkspace) return null
      const merged: WorkspaceSettings = { ...activeWorkspace.settings, ...patch }
      // Optimistic local update for snappy theme/density switches
      setWorkspaces((prev) =>
        prev.map((w) => (w.id === activeWorkspace.id ? { ...w, settings: merged } : w)),
      )
      try {
        const res = await rpcExpect(
          {
            op: "updateWorkspaceSettings",
            params: { workspaceId: activeWorkspace.id, settings: merged },
          },
          "workspace",
        )
        setWorkspaces((prev) => prev.map((w) => (w.id === res.value.id ? res.value : w)))
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save settings")
        // Revert by reloading
        await loadWorkspaceData(activeWorkspace.id)
        return null
      }
    },
    [activeWorkspace, loadWorkspaceData],
  )

  const setTheme = React.useCallback(
    async (theme: Theme) => {
      await updateSettings({ theme })
    },
    [updateSettings],
  )

  const upsertCustomPropertyDef = React.useCallback(
    async (def: CustomPropertyDef): Promise<Workspace | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "upsertCustomPropertyDef", params: { workspaceId: activeWorkspaceId, def } },
          "workspace",
        )
        setWorkspaces((prev) => prev.map((w) => (w.id === res.value.id ? res.value : w)))
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save property")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const deleteCustomPropertyDef = React.useCallback(
    async (propertyId: string): Promise<Workspace | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "deleteCustomPropertyDef", params: { workspaceId: activeWorkspaceId, propertyId } },
          "workspace",
        )
        setWorkspaces((prev) => prev.map((w) => (w.id === res.value.id ? res.value : w)))
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete property")
        return null
      }
    },
    [activeWorkspaceId],
  )

  // --- Document RPC Mutations ---
  const onDocMutated = React.useCallback(
    (doc: Doc, databases?: Record<string, DatabaseModel>) => {
      setDocBundles((prev) => {
        const existing = prev[doc.id]
        const nextDatabases = databases
          ? { ...(existing?.databases ?? {}), ...databases }
          : (existing?.databases ?? {})
        return {
          ...prev,
          [doc.id]: {
            doc,
            databases: nextDatabases,
            backlinks: existing?.backlinks ?? [],
            canUndo: true,
            canRedo: false,
            loading: false,
          },
        }
      })

      setAllDocsRaw((prev) => {
        const idx = prev.findIndex((d) => d.id === doc.id)
        const updated = docToSummaryUpdate(doc, idx >= 0 ? prev[idx] : undefined)
        if (idx < 0) return [updated, ...prev]
        const next = prev.slice()
        next[idx] = updated
        return next
      })

      // If any database block references a database not yet cached, load it quietly
      if (activeWorkspaceId) {
        const neededIds = extractDatabaseIds(doc)
        if (neededIds.length > 0) {
          setDocBundles((curr) => {
            const entry = curr[doc.id]
            const missing = neededIds.filter((id) => !entry?.databases[id])
            if (missing.length > 0) {
              void Promise.all(
                missing.map(async (databaseId) => {
                  try {
                    const res = await rpcExpect(
                      { op: "getDatabase", params: { workspaceId: activeWorkspaceId, databaseId } },
                      "database",
                    )
                    setDocBundles((latest) => {
                      const e = latest[doc.id]
                      if (!e) return latest
                      return {
                        ...latest,
                        [doc.id]: {
                          ...e,
                          databases: { ...e.databases, [res.value.id]: res.value },
                        },
                      }
                    })
                  } catch {
                    // ignore missing DB
                  }
                }),
              )
            }
            return curr
          })
        }
      }
    },
    [activeWorkspaceId],
  )

  const createDoc = React.useCallback(
    async (opts?: {
      title?: string | null
      mode?: DocMode | null
      folderId?: string | null
      templateId?: DocId | null
      tags?: string[]
      isTemplate?: boolean
      openIn?: OpenDocOptions["openIn"]
    }): Promise<Doc | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          {
            op: "createDoc",
            params: {
              workspaceId: activeWorkspaceId,
              title: opts?.title ?? null,
              mode: opts?.mode ?? null,
              folderId: opts?.folderId ?? null,
              templateId: opts?.templateId ?? null,
              tags: opts?.tags ?? [],
              isTemplate: opts?.isTemplate ?? false,
            },
          },
          "doc",
        )
        const doc = res.value
        onDocMutated(doc)
        openDoc(doc.id, { mode: doc.meta.primaryMode, openIn: opts?.openIn ?? "active" })
        return doc
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to create document")
        return null
      }
    },
    [activeWorkspaceId, onDocMutated, openDoc],
  )

  const triggerNewDoc = React.useCallback(
    async (folderId?: string | null) => {
      const defaultMode = activeWorkspace?.settings.defaultDocMode ?? "page"
      if (defaultMode === "ask") {
        pendingFolderForNewDocRef.current = folderId ?? null
        setNewDocPromptOpen(true)
        return
      }
      await createDoc({
        mode: defaultMode === "edgeless" ? "edgeless" : "page",
        folderId: folderId ?? null,
      })
    },
    [activeWorkspace?.settings.defaultDocMode, createDoc],
  )

  const createLinkedDoc = React.useCallback(
    async (title: string): Promise<Doc> => {
      if (!activeWorkspaceId) throw new Error("No active workspace")
      const res = await rpcExpect(
        {
          op: "createDoc",
          params: {
            workspaceId: activeWorkspaceId,
            title: title.trim() || "Untitled",
            mode: "page",
          },
        },
        "doc",
      )
      onDocMutated(res.value)
      return res.value
    },
    [activeWorkspaceId, onDocMutated],
  )

  const updateDocMeta = React.useCallback(
    async (docId: DocId, patch: Partial<DocMeta>): Promise<Doc | null> => {
      if (!activeWorkspaceId) return null
      try {
        let currentDoc: Doc | undefined = docBundles[docId]?.doc
        if (!currentDoc) {
          const loaded = await loadDocBundle(docId)
          currentDoc = loaded?.doc
        }
        if (!currentDoc) return null
        const mergedMeta: DocMeta = { ...currentDoc.meta, ...patch }
        const res = await rpcExpect(
          {
            op: "updateDocMeta",
            params: { workspaceId: activeWorkspaceId, docId, meta: mergedMeta },
          },
          "doc",
        )
        onDocMutated(res.value)
        // Sync favorites list if favorite changed
        if (patch.favorite !== undefined) {
          const favsRes = await rpcExpect(
            { op: "listFavorites", params: { workspaceId: activeWorkspaceId } },
            "favorites",
          )
          setFavorites(favsRes.value.slice().sort((a, b) => a.order - b.order))
        }
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to update document")
        return null
      }
    },
    [activeWorkspaceId, docBundles, loadDocBundle, onDocMutated],
  )

  const setDocMode = React.useCallback(
    async (docId: DocId, mode: DocMode) => {
      // Update active tab override immediately for zero-lag transition
      setTabs((prev) =>
        prev.map((tab) =>
          tab.target.kind === "doc" && tab.target.docId === docId
            ? { ...tab, target: { ...tab.target, modeOverride: mode } }
            : tab,
        ),
      )
      await updateDocMeta(docId, { primaryMode: mode })
    },
    [updateDocMeta],
  )

  const toggleActiveDocMode = React.useCallback(async () => {
    if (!activeDocId) return
    const nextMode: DocMode = activeDocMode === "page" ? "edgeless" : "page"
    await setDocMode(activeDocId, nextMode)
  }, [activeDocId, activeDocMode, setDocMode])

  const duplicateDoc = React.useCallback(
    async (docId: DocId): Promise<Doc | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "duplicateDoc", params: { workspaceId: activeWorkspaceId, docId } },
          "doc",
        )
        onDocMutated(res.value)
        openDoc(res.value.id)
        toast.success(`Duplicated as "${res.value.meta.title}"`)
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to duplicate document")
        return null
      }
    },
    [activeWorkspaceId, onDocMutated, openDoc],
  )

  const saveDocAsTemplate = React.useCallback(
    async (docId: DocId, title?: string): Promise<Doc | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          {
            op: "saveDocAsTemplate",
            params: { workspaceId: activeWorkspaceId, docId, title: title ?? null },
          },
          "doc",
        )
        onDocMutated(res.value)
        toast.success(`Saved template "${res.value.meta.title}"`)
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save template")
        return null
      }
    },
    [activeWorkspaceId, onDocMutated],
  )

  const trashDoc = React.useCallback(
    async (docId: DocId) => {
      if (!activeWorkspaceId) return
      try {
        const res = await rpcExpect(
          { op: "trashDoc", params: { workspaceId: activeWorkspaceId, docId } },
          "doc",
        )
        setAllDocsRaw((prev) =>
          prev.map((d) =>
            d.id === docId
              ? {
                  ...d,
                  trashed: res.value.meta.trashed,
                  trashedAt: res.value.meta.trashedAt ?? new Date().toISOString(),
                }
              : d,
          ),
        )
        setFavorites((prev) =>
          prev.filter((f) => !(f.target.kind === "doc" && f.target.docId === docId)),
        )
        if (peekDocId === docId) setPeekDocId(null)
        // If current tab was showing this doc, jump to All Docs
        setTabs((prev) =>
          prev.map((tab) =>
            tab.target.kind === "doc" && tab.target.docId === docId
              ? { ...tab, target: { kind: "all-docs" } }
              : tab,
          ),
        )
        toast.success("Moved document to Trash")
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to trash document")
      }
    },
    [activeWorkspaceId, peekDocId],
  )

  const restoreDoc = React.useCallback(
    async (docId: DocId) => {
      if (!activeWorkspaceId) return
      try {
        const res = await rpcExpect(
          { op: "restoreDoc", params: { workspaceId: activeWorkspaceId, docId } },
          "doc",
        )
        setAllDocsRaw((prev) =>
          prev.map((d) =>
            d.id === docId
              ? { ...d, trashed: res.value.meta.trashed, trashedAt: res.value.meta.trashedAt }
              : d,
          ),
        )
        toast.success("Restored document")
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to restore document")
      }
    },
    [activeWorkspaceId],
  )

  const deleteDocPermanently = React.useCallback(
    async (docId: DocId) => {
      if (!activeWorkspaceId) return
      try {
        await rpcExpect(
          { op: "deleteDocPermanently", params: { workspaceId: activeWorkspaceId, docId } },
          "ack",
        )
        setAllDocsRaw((prev) => prev.filter((d) => d.id !== docId))
        setDocBundles((prev) => {
          const next = { ...prev }
          delete next[docId]
          return next
        })
        toast.success("Permanently deleted document")
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete document")
      }
    },
    [activeWorkspaceId],
  )

  const emptyTrash = React.useCallback(async () => {
    if (!activeWorkspaceId) return
    try {
      const res = await rpcExpect(
        { op: "emptyTrash", params: { workspaceId: activeWorkspaceId } },
        "count",
      )
      setAllDocsRaw((prev) => prev.filter((d) => !d.trashed))
      toast.success(`Emptied Trash (${res.value} removed)`)
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to empty trash")
    }
  }, [activeWorkspaceId])

  const undoDoc = React.useCallback(
    async (docId: DocId) => {
      if (!activeWorkspaceId) return
      try {
        const res = await rpcExpect(
          { op: "undo", params: { workspaceId: activeWorkspaceId, docId } },
          "undoRedo",
        )
        const { doc, applied, canUndo, canRedo } = res.value
        setDocBundles((prev) => {
          const existing = prev[docId]
          return {
            ...prev,
            [docId]: {
              doc,
              databases: existing?.databases ?? {},
              backlinks: existing?.backlinks ?? [],
              canUndo,
              canRedo,
              loading: false,
            },
          }
        })
        setAllDocsRaw((prev) =>
          prev.map((d) => (d.id === doc.id ? docToSummaryUpdate(doc, d) : d)),
        )
        if (applied) {
          void loadDocBundle(docId, { force: true })
        }
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Undo failed")
      }
    },
    [activeWorkspaceId, loadDocBundle],
  )

  const redoDoc = React.useCallback(
    async (docId: DocId) => {
      if (!activeWorkspaceId) return
      try {
        const res = await rpcExpect(
          { op: "redo", params: { workspaceId: activeWorkspaceId, docId } },
          "undoRedo",
        )
        const { doc, applied, canUndo, canRedo } = res.value
        setDocBundles((prev) => {
          const existing = prev[docId]
          return {
            ...prev,
            [docId]: {
              doc,
              databases: existing?.databases ?? {},
              backlinks: existing?.backlinks ?? [],
              canUndo,
              canRedo,
              loading: false,
            },
          }
        })
        setAllDocsRaw((prev) =>
          prev.map((d) => (d.id === doc.id ? docToSummaryUpdate(doc, d) : d)),
        )
        if (applied) {
          void loadDocBundle(docId, { force: true })
        }
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Redo failed")
      }
    },
    [activeWorkspaceId, loadDocBundle],
  )

  const openJournalForDate = React.useCallback(
    async (date: string): Promise<Doc | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "getOrCreateJournal", params: { workspaceId: activeWorkspaceId, date } },
          "doc",
        )
        onDocMutated(res.value)
        openDoc(res.value.id)
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to open journal")
        return null
      }
    },
    [activeWorkspaceId, onDocMutated, openDoc],
  )

  const openTodayJournal = React.useCallback(async () => {
    return openJournalForDate(todayIsoDate())
  }, [openJournalForDate])

  // --- Export Helpers ---
  const exportDocFile = React.useCallback(
    async (docId: DocId, format: ExportFormat) => {
      if (!activeWorkspaceId) return
      try {
        const res = await rpcExpect(
          { op: "exportDoc", params: { workspaceId: activeWorkspaceId, docId, format } },
          "exportedFile",
        )
        const file = res.value
        if (file.contentUtf8 !== undefined) {
          downloadTextFile(file.filename, file.contentUtf8, file.mime)
        } else if (file.contentBase64 !== undefined) {
          downloadBase64File(file.filename, file.contentBase64, file.mime)
        }
        toast.success(`Exported ${file.filename}`)
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Export failed")
      }
    },
    [activeWorkspaceId],
  )

  const exportWorkspaceArchive = React.useCallback(async () => {
    if (!activeWorkspaceId) return
    try {
      const res = await rpcExpect(
        { op: "exportWorkspaceZip", params: { workspaceId: activeWorkspaceId } },
        "exportedWorkspaceZip",
      )
      downloadBase64File(res.value.filename, res.value.archiveBase64, "application/zip")
      toast.success(`Exported backup ${res.value.filename}`)
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Workspace backup failed")
    }
  }, [activeWorkspaceId])

  // --- Organization RPC Mutations ---
  const upsertCollection = React.useCallback(
    async (collection: Collection): Promise<Collection | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "upsertCollection", params: { workspaceId: activeWorkspaceId, collection } },
          "collection",
        )
        setCollections((prev) =>
          prev.some((c) => c.id === res.value.id)
            ? prev.map((c) => (c.id === res.value.id ? res.value : c))
            : [...prev, res.value],
        )
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save collection")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const deleteCollection = React.useCallback(
    async (collectionId: string) => {
      if (!activeWorkspaceId) return
      try {
        await rpcExpect(
          { op: "deleteCollection", params: { workspaceId: activeWorkspaceId, collectionId } },
          "ack",
        )
        setCollections((prev) => prev.filter((c) => c.id !== collectionId))
        setFavorites((prev) =>
          prev.filter(
            (f) => !(f.target.kind === "collection" && f.target.collectionId === collectionId),
          ),
        )
        toast.success("Collection deleted")
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete collection")
      }
    },
    [activeWorkspaceId],
  )

  const saveFiltersAsCollection = React.useCallback(
    async (params: {
      name: string
      rules: CollectionRule[]
      matchAll: boolean
      groupBy?: GroupByParams | null
      orderBy?: OrderByParams | null
      allowList?: DocId[]
    }): Promise<Collection | null> => {
      if (!activeWorkspaceId) return null
      const now = new Date().toISOString()
      const created = await upsertCollection({
        id: "",
        workspaceId: activeWorkspaceId,
        name: params.name.trim() || "Untitled Collection",
        icon: "sparkles",
        allowList: params.allowList ?? [],
        rules: params.rules,
        matchAll: params.matchAll,
        groupBy: params.groupBy ?? null,
        orderBy: params.orderBy ?? null,
        createdAt: now,
        updatedAt: now,
      })
      if (created) {
        toast.success(`Saved collection "${created.name}"`)
        openView({ kind: "collection", collectionId: created.id })
      }
      return created
    },
    [activeWorkspaceId, openView, upsertCollection],
  )

  const upsertTag = React.useCallback(
    async (tag: { id?: string; name: string; color: string }): Promise<Tag | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          {
            op: "upsertTag",
            params: {
              workspaceId: activeWorkspaceId,
              tag: {
                id: tag.id ?? "",
                workspaceId: activeWorkspaceId,
                name: tag.name.trim(),
                color: tag.color,
                createdAt: new Date().toISOString(),
              },
            },
          },
          "tag",
        )
        setTags((prev) =>
          prev.some((t) => t.id === res.value.id)
            ? prev.map((t) => (t.id === res.value.id ? res.value : t))
            : [...prev, res.value],
        )
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save tag")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const deleteTag = React.useCallback(
    async (tagId: string) => {
      if (!activeWorkspaceId) return
      try {
        await rpcExpect(
          { op: "deleteTag", params: { workspaceId: activeWorkspaceId, tagId } },
          "ack",
        )
        setTags((prev) => prev.filter((t) => t.id !== tagId))
        await loadWorkspaceData(activeWorkspaceId)
        toast.success("Tag deleted")
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete tag")
      }
    },
    [activeWorkspaceId, loadWorkspaceData],
  )

  const upsertFolder = React.useCallback(
    async (folder: {
      id?: string
      parentId?: string | null
      name: string
      icon?: string | null
      order?: number
    }): Promise<FolderNode | null> => {
      if (!activeWorkspaceId) return null
      try {
        const now = new Date().toISOString()
        const existing = folder.id ? folders.find((f) => f.id === folder.id) : undefined
        const res = await rpcExpect(
          {
            op: "upsertFolder",
            params: {
              workspaceId: activeWorkspaceId,
              folder: {
                id: folder.id ?? "",
                workspaceId: activeWorkspaceId,
                parentId: folder.parentId !== undefined ? folder.parentId : (existing?.parentId ?? null),
                name: folder.name.trim(),
                icon: folder.icon !== undefined ? folder.icon : (existing?.icon ?? "folder"),
                order: folder.order ?? existing?.order ?? folders.length,
                createdAt: existing?.createdAt ?? now,
                updatedAt: now,
              },
            },
          },
          "folder",
        )
        setFolders((prev) =>
          prev.some((f) => f.id === res.value.id)
            ? prev.map((f) => (f.id === res.value.id ? res.value : f))
            : [...prev, res.value],
        )
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save folder")
        return null
      }
    },
    [activeWorkspaceId, folders],
  )

  const deleteFolder = React.useCallback(
    async (folderId: string) => {
      if (!activeWorkspaceId) return
      try {
        await rpcExpect(
          { op: "deleteFolder", params: { workspaceId: activeWorkspaceId, folderId } },
          "ack",
        )
        await loadWorkspaceData(activeWorkspaceId)
        toast.success("Folder deleted")
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete folder")
      }
    },
    [activeWorkspaceId, loadWorkspaceData],
  )

  const moveDocToFolder = React.useCallback(
    async (docId: DocId, folderId: string | null) => {
      const updated = await updateDocMeta(docId, { folderId })
      if (updated) {
        toast.success(folderId ? "Moved document into folder" : "Moved document to workspace root")
      }
    },
    [updateDocMeta],
  )

  const toggleFavorite = React.useCallback(
    async (target: FavoriteTarget) => {
      if (!activeWorkspaceId) return
      const existing = favorites.find((f) => {
        if (f.target.kind !== target.kind) return false
        if (f.target.kind === "doc" && target.kind === "doc") return f.target.docId === target.docId
        if (f.target.kind === "collection" && target.kind === "collection") {
          return f.target.collectionId === target.collectionId
        }
        if (f.target.kind === "folder" && target.kind === "folder") {
          return f.target.folderId === target.folderId
        }
        if (f.target.kind === "tag" && target.kind === "tag") {
          return f.target.tagId === target.tagId
        }
        return false
      })

      try {
        if (existing) {
          await rpcExpect(
            { op: "deleteFavorite", params: { workspaceId: activeWorkspaceId, favoriteId: existing.id } },
            "ack",
          )
          setFavorites((prev) => prev.filter((f) => f.id !== existing.id))
          if (target.kind === "doc") {
            setAllDocsRaw((prev) =>
              prev.map((d) => (d.id === target.docId ? { ...d, favorite: false } : d)),
            )
            setDocBundles((prev) => {
              const e = prev[target.docId]
              if (!e) return prev
              return { ...prev, [target.docId]: { ...e, doc: { ...e.doc, meta: { ...e.doc.meta, favorite: false } } } }
            })
          }
        } else {
          const res = await rpcExpect(
            {
              op: "upsertFavorite",
              params: {
                workspaceId: activeWorkspaceId,
                item: {
                  id: "",
                  workspaceId: activeWorkspaceId,
                  target,
                  order: favorites.length,
                  createdAt: new Date().toISOString(),
                },
              },
            },
            "favorite",
          )
          setFavorites((prev) => [...prev, res.value].sort((a, b) => a.order - b.order))
          if (target.kind === "doc") {
            setAllDocsRaw((prev) =>
              prev.map((d) => (d.id === target.docId ? { ...d, favorite: true } : d)),
            )
            setDocBundles((prev) => {
              const e = prev[target.docId]
              if (!e) return prev
              return { ...prev, [target.docId]: { ...e, doc: { ...e.doc, meta: { ...e.doc.meta, favorite: true } } } }
            })
          }
        }
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to update favorite")
      }
    },
    [activeWorkspaceId, favorites],
  )

  const removeFavorite = React.useCallback(
    async (favoriteId: string) => {
      if (!activeWorkspaceId) return
      const targetFav = favorites.find((f) => f.id === favoriteId)
      try {
        await rpcExpect(
          { op: "deleteFavorite", params: { workspaceId: activeWorkspaceId, favoriteId } },
          "ack",
        )
        setFavorites((prev) => prev.filter((f) => f.id !== favoriteId))
        if (targetFav?.target.kind === "doc") {
          const docId = targetFav.target.docId
          setAllDocsRaw((prev) => prev.map((d) => (d.id === docId ? { ...d, favorite: false } : d)))
        }
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to unpin favorite")
      }
    },
    [activeWorkspaceId, favorites],
  )

  const reorderFavorite = React.useCallback(
    async (favoriteId: string, direction: "up" | "down") => {
      if (!activeWorkspaceId) return
      const sorted = favorites.slice().sort((a, b) => a.order - b.order)
      const idx = sorted.findIndex((f) => f.id === favoriteId)
      const swapIdx = direction === "up" ? idx - 1 : idx + 1
      if (idx < 0 || swapIdx < 0 || swapIdx >= sorted.length) return
      const next = sorted.slice()
      const tmp = next[idx]
      next[idx] = next[swapIdx]
      next[swapIdx] = tmp
      const reindexed = next.map((item, i) => ({ ...item, order: i }))
      setFavorites(reindexed)
      try {
        await Promise.all([
          rpcExpect(
            { op: "upsertFavorite", params: { workspaceId: activeWorkspaceId, item: reindexed[idx] } },
            "favorite",
          ),
          rpcExpect(
            { op: "upsertFavorite", params: { workspaceId: activeWorkspaceId, item: reindexed[swapIdx] } },
            "favorite",
          ),
        ])
      } catch {
        await loadWorkspaceData(activeWorkspaceId)
      }
    },
    [activeWorkspaceId, favorites, loadWorkspaceData],
  )

  // --- Comments & Snapshots ---
  const addComment = React.useCallback(
    async (
      docId: DocId,
      body: string,
      opts?: { blockId?: string | null; anchorQuote?: string | null; author?: string },
    ): Promise<LocalComment | null> => {
      if (!activeWorkspaceId || !body.trim()) return null
      try {
        const res = await rpcExpect(
          {
            op: "addComment",
            params: {
              workspaceId: activeWorkspaceId,
              docId,
              blockId: opts?.blockId ?? null,
              anchorQuote: opts?.anchorQuote ?? null,
              author: opts?.author ?? "You",
              body: body.trim(),
            },
          },
          "comment",
        )
        setDocBundles((prev) => {
          const entry = prev[docId]
          if (!entry) return prev
          return {
            ...prev,
            [docId]: {
              ...entry,
              doc: { ...entry.doc, comments: [...entry.doc.comments, res.value] },
            },
          }
        })
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to add comment")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const replyComment = React.useCallback(
    async (
      docId: DocId,
      commentId: string,
      body: string,
      author = "You",
    ): Promise<LocalComment | null> => {
      if (!activeWorkspaceId || !body.trim()) return null
      try {
        const res = await rpcExpect(
          {
            op: "replyComment",
            params: { workspaceId: activeWorkspaceId, docId, commentId, author, body: body.trim() },
          },
          "comment",
        )
        setDocBundles((prev) => {
          const entry = prev[docId]
          if (!entry) return prev
          return {
            ...prev,
            [docId]: {
              ...entry,
              doc: {
                ...entry.doc,
                comments: entry.doc.comments.map((c) => (c.id === commentId ? res.value : c)),
              },
            },
          }
        })
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to reply to comment")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const resolveComment = React.useCallback(
    async (docId: DocId, commentId: string, resolved: boolean): Promise<LocalComment | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          {
            op: "resolveComment",
            params: { workspaceId: activeWorkspaceId, docId, commentId, resolved },
          },
          "comment",
        )
        setDocBundles((prev) => {
          const entry = prev[docId]
          if (!entry) return prev
          return {
            ...prev,
            [docId]: {
              ...entry,
              doc: {
                ...entry.doc,
                comments: entry.doc.comments.map((c) => (c.id === commentId ? res.value : c)),
              },
            },
          }
        })
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to update comment")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const deleteComment = React.useCallback(
    async (docId: DocId, commentId: string) => {
      if (!activeWorkspaceId) return
      try {
        await rpcExpect(
          { op: "deleteComment", params: { workspaceId: activeWorkspaceId, docId, commentId } },
          "ack",
        )
        setDocBundles((prev) => {
          const entry = prev[docId]
          if (!entry) return prev
          return {
            ...prev,
            [docId]: {
              ...entry,
              doc: {
                ...entry.doc,
                comments: entry.doc.comments.filter((c) => c.id !== commentId),
              },
            },
          }
        })
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to delete comment")
      }
    },
    [activeWorkspaceId],
  )

  const createSnapshot = React.useCallback(
    async (docId: DocId, label?: string): Promise<DocSnapshotMeta | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          {
            op: "createSnapshot",
            params: { workspaceId: activeWorkspaceId, docId, label: label ?? null },
          },
          "snapshotMeta",
        )
        toast.success("Saved local snapshot")
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to save snapshot")
        return null
      }
    },
    [activeWorkspaceId],
  )

  const listSnapshots = React.useCallback(
    async (docId: DocId): Promise<DocSnapshotMeta[]> => {
      if (!activeWorkspaceId) return []
      try {
        const res = await rpcExpect(
          { op: "listSnapshots", params: { workspaceId: activeWorkspaceId, docId } },
          "snapshotMetas",
        )
        return res.value
      } catch {
        return []
      }
    },
    [activeWorkspaceId],
  )

  const restoreSnapshot = React.useCallback(
    async (docId: DocId, snapshotId: string): Promise<Doc | null> => {
      if (!activeWorkspaceId) return null
      try {
        const res = await rpcExpect(
          { op: "restoreSnapshot", params: { workspaceId: activeWorkspaceId, docId, snapshotId } },
          "doc",
        )
        onDocMutated(res.value)
        await loadDocBundle(docId, { force: true })
        toast.success("Restored snapshot")
        return res.value
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to restore snapshot")
        return null
      }
    },
    [activeWorkspaceId, loadDocBundle, onDocMutated],
  )

  // --- Global Keyboard Shortcuts ---
  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey
      const key = e.key.toLowerCase()

      if (mod && key === "k") {
        e.preventDefault()
        setQuickSearchOpen((v) => !v)
        return
      }

      if (mod && key === "j") {
        e.preventDefault()
        setAiCopilotOpen((v) => !v)
        return
      }

      if (mod && key === "n" && !e.shiftKey) {
        e.preventDefault()
        void triggerNewDoc()
        return
      }

      if (e.altKey && !mod && key === "s") {
        if (activeDocId) {
          e.preventDefault()
          void toggleActiveDocMode()
        }
        return
      }

      if (mod && e.key === "\\") {
        e.preventDefault()
        setSidebarOpen((v) => !v)
        return
      }

      if ((mod && e.key === "/") || (!mod && !e.altKey && e.key === "?" && !isEditableElement(e.target))) {
        e.preventDefault()
        openSettings("shortcuts")
        return
      }

      if (mod && key === "z" && !e.defaultPrevented && !isEditableElement(e.target)) {
        if (activeDocId) {
          e.preventDefault()
          if (e.shiftKey) {
            void redoDoc(activeDocId)
          } else {
            void undoDoc(activeDocId)
          }
        }
        return
      }

      if (e.ctrlKey && !e.metaKey && key === "y" && !e.defaultPrevented && !isEditableElement(e.target)) {
        if (activeDocId) {
          e.preventDefault()
          void redoDoc(activeDocId)
        }
      }
    }

    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [activeDocId, openSettings, redoDoc, toggleActiveDocMode, triggerNewDoc, undoDoc])

  // --- Tauri Native Desktop Menu Event Listener ---
  React.useEffect(() => {
    if (!isTauriRuntime()) return
    let unlisten: (() => void) | null = null
    let cancelled = false

    import("@tauri-apps/api/event")
      .then(async ({ listen }) => {
        if (cancelled) return
        const fn = await listen<{ action?: string }>("la:menu-action", (event) => {
          const action = event.payload?.action
          switch (action) {
            case "new-document":
              void triggerNewDoc()
              break
            case "import":
              openImportExport("import")
              break
            case "export":
              openImportExport("export")
              break
            case "find":
              window.dispatchEvent(new CustomEvent("la:find-in-page"))
              break
            case "quick-search":
              setQuickSearchOpen(true)
              break
            case "toggle-mode":
              void toggleActiveDocMode()
              break
            case "toggle-sidebar":
              setSidebarOpen((v) => !v)
              break
            case "shortcuts":
              openSettings("shortcuts")
              break
            case "about":
              setAboutOpen(true)
              break
            default:
              break
          }
        })
        if (cancelled) {
          fn()
        } else {
          unlisten = fn
        }
      })
      .catch(() => {
        // Not running in Tauri WebView
      })

    return () => {
      cancelled = true
      unlisten?.()
    }
  }, [openImportExport, openSettings, toggleActiveDocMode, triggerNewDoc])

  const value = React.useMemo<WorkspaceContextValue>(
    () => ({
      workspaces,
      activeWorkspaceId,
      activeWorkspace,
      docs,
      trashedDocs,
      templates,
      collections,
      tags,
      folders,
      favorites,
      docBundles,
      loading,
      error,

      tabs,
      activeTabId,
      activeTab,
      activeDocId,
      activeDocBundle,
      activeDocMode,
      splitPane,
      peekDocId,
      sidebarOpen,
      setSidebarOpen,
      mobileDrawerOpen,
      setMobileDrawerOpen,
      inspectorOpen,
      setInspectorOpen,
      inspectorTab,
      setInspectorTab,
      aiCopilotOpen,
      setAiCopilotOpen,
      toggleAiCopilot,
      quickSearchOpen,
      setQuickSearchOpen,
      settingsOpen,
      setSettingsOpen,
      settingsInitialTab,
      openSettings,
      importExportOpen,
      setImportExportOpen,
      importExportMode,
      openImportExport,
      newDocPromptOpen,
      setNewDocPromptOpen,
      aboutOpen,
      setAboutOpen,
      presentationRequest,
      requestPresentation,
      scrollToBlockRef,
      scrollToBlock,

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
      closeSplitView,
      openPeek,
      closePeek,

      refreshWorkspace,
      selectWorkspace,
      createWorkspace,
      updateWorkspaceMeta,
      deleteWorkspace,
      updateSettings,
      setTheme,
      upsertCustomPropertyDef,
      deleteCustomPropertyDef,

      loadDocBundle,
      onDocMutated,
      createDoc,
      triggerNewDoc,
      createLinkedDoc,
      updateDocMeta,
      setDocMode,
      toggleActiveDocMode,
      duplicateDoc,
      saveDocAsTemplate,
      trashDoc,
      restoreDoc,
      deleteDocPermanently,
      emptyTrash,
      undoDoc,
      redoDoc,
      openJournalForDate,
      openTodayJournal,

      exportDocFile,
      exportWorkspaceArchive,

      upsertCollection,
      deleteCollection,
      saveFiltersAsCollection,
      upsertTag,
      deleteTag,
      upsertFolder,
      deleteFolder,
      moveDocToFolder,
      toggleFavorite,
      removeFavorite,
      reorderFavorite,

      addComment,
      replyComment,
      resolveComment,
      deleteComment,
      createSnapshot,
      listSnapshots,
      restoreSnapshot,
    }),
    [
      workspaces,
      activeWorkspaceId,
      activeWorkspace,
      docs,
      trashedDocs,
      templates,
      collections,
      tags,
      folders,
      favorites,
      docBundles,
      loading,
      error,
      tabs,
      activeTabId,
      activeTab,
      activeDocId,
      activeDocBundle,
      activeDocMode,
      splitPane,
      peekDocId,
      sidebarOpen,
      mobileDrawerOpen,
      inspectorOpen,
      inspectorTab,
      aiCopilotOpen,
      toggleAiCopilot,
      quickSearchOpen,
      settingsOpen,
      settingsInitialTab,
      openSettings,
      importExportOpen,
      importExportMode,
      openImportExport,
      newDocPromptOpen,
      aboutOpen,
      presentationRequest,
      requestPresentation,
      scrollToBlock,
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
      closeSplitView,
      openPeek,
      closePeek,
      refreshWorkspace,
      selectWorkspace,
      createWorkspace,
      updateWorkspaceMeta,
      deleteWorkspace,
      updateSettings,
      setTheme,
      upsertCustomPropertyDef,
      deleteCustomPropertyDef,
      loadDocBundle,
      onDocMutated,
      createDoc,
      triggerNewDoc,
      createLinkedDoc,
      updateDocMeta,
      setDocMode,
      toggleActiveDocMode,
      duplicateDoc,
      saveDocAsTemplate,
      trashDoc,
      restoreDoc,
      deleteDocPermanently,
      emptyTrash,
      undoDoc,
      redoDoc,
      openJournalForDate,
      openTodayJournal,
      exportDocFile,
      exportWorkspaceArchive,
      upsertCollection,
      deleteCollection,
      saveFiltersAsCollection,
      upsertTag,
      deleteTag,
      upsertFolder,
      deleteFolder,
      moveDocToFolder,
      toggleFavorite,
      removeFavorite,
      reorderFavorite,
      addComment,
      replyComment,
      resolveComment,
      deleteComment,
      createSnapshot,
      listSnapshots,
      restoreSnapshot,
    ],
  )

  return <WorkspaceContext.Provider value={value}>{children}</WorkspaceContext.Provider>
}
