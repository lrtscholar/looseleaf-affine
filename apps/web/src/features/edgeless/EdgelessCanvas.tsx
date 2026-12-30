import * as React from "react"
import { toast } from "sonner"
import type {
  CanvasAlignment,
  ConnectorEndpoint,
  DatabaseModel,
  Doc,
  EdgelessBackground,
  EdgelessElement,
  ElementId,
  MindmapLayout,
  MindmapNode,
  MindmapStyle,
  Viewport,
  XYWH,
  ZOrderAction,
} from "@/api/types"
import { rpcExpect, uploadBlob } from "@/api/client"
import { TooltipProvider } from "@/components/ui/tooltip"
import { svgToPngDataUrl } from "@/lib/sketch-export"
import { BackgroundLayer } from "@/features/edgeless/components/BackgroundLayer"
import { EdgelessToolbar } from "@/features/edgeless/components/EdgelessToolbar"
import { WorldElements } from "@/features/edgeless/components/ElementRenderer"
import { MindmapImportDialog } from "@/features/edgeless/components/MindmapImportDialog"
import { PresentationOverlay } from "@/features/edgeless/components/PresentationOverlay"
import { SelectionOverlay } from "@/features/edgeless/components/SelectionOverlay"
import { SelectionToolbar } from "@/features/edgeless/components/SelectionToolbar"
import { ZoomMinimapControls } from "@/features/edgeless/components/ZoomMinimapControls"
import {
  getElementAnchorWorldPoint,
  MAGNETIC_ANCHORS,
  routeConnectorEndpoints,
  waypointsBounds,
} from "@/features/edgeless/connector-routing"
import {
  clamp,
  combinedBounds,
  computeSmartGuides,
  createId,
  elementBounds,
  fitBoundsInViewport,
  frameCapturedElementIds,
  GRID_SIZE,
  MAX_ZOOM,
  MIN_ZOOM,
  normalizeXYWH,
  orderedPresentationFrames,
  rectCenter,
  rectsIntersect,
  screenToWorld,
  snapValue,
  strokeIntersectsCircle,
  zoomAroundScreenPoint,
} from "@/features/edgeless/geometry"
import {
  addMindmapChild,
  addMindmapSibling,
  createStarterMindmapRoot,
  deleteMindmapNode,
  layoutMindmap,
  reparentMindmapNode,
  toggleMindmapCollapse,
  updateMindmapNodeText,
} from "@/features/edgeless/mindmap-layout"
import {
  DEFAULT_TOOL_DEFAULTS,
  FRAME_PRESETS,
  type DraftBrush,
  type DraftConnector,
  type EdgelessCanvasProps,
  type EdgelessTool,
  type MarqueeRect,
  type SmartGuide,
  type ToolDefaults,
  type TransformHandle,
} from "@/features/edgeless/types"

type DragSession =
  | {
      kind: "pan"
      startClientX: number
      startClientY: number
      startViewport: Viewport
    }
  | {
      kind: "move"
      startWorld: [number, number]
      startClientX: number
      startClientY: number
      pointerId: number
      captured: boolean
      movedIds: ElementId[]
      initialMap: Record<ElementId, XYWH>
      initialPointsMap: Record<ElementId, [number, number, number][]>
      initialConnectorMap: Record<
        ElementId,
        { source: ConnectorEndpoint; target: ConnectorEndpoint }
      >
      hasMoved: boolean
    }
  | {
      kind: "marquee"
      startWorld: [number, number]
    }
  | {
      kind: "resize"
      handle: Exclude<TransformHandle, "rotate">
      startWorld: [number, number]
      initialBounds: XYWH
      initialMap: Record<ElementId, XYWH>
      ids: ElementId[]
    }
  | {
      kind: "rotate"
      elementId: ElementId
      center: [number, number]
      startAngle: number
      initialRotate: number
    }
  | {
      kind: "drawShape"
      startWorld: [number, number]
      elementId: ElementId
    }
  | {
      kind: "drawFrame"
      startWorld: [number, number]
      elementId: ElementId
    }
  | {
      kind: "connector"
      sourceElementId: ElementId | null
      sourceAnchor: [number, number]
      sourcePoint: [number, number]
    }
  | {
      kind: "brush"
      brushKind: "brush" | "highlighter"
    }
  | {
      kind: "eraser"
      erasedIds: Set<ElementId>
    }
  | {
      kind: "reparentMindmap"
      elementId: ElementId
      sourceNodeId: string
      startClientX: number
      startClientY: number
      pointerId: number
      captured: boolean
      activated: boolean
    }

function isEditableEventTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  const tag = target.tagName
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return true
  if (target.isContentEditable) return true
  return target.closest("[contenteditable='true']") !== null
}

function triggerFileDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob)
  const a = document.createElement("a")
  a.href = url
  a.download = filename
  document.body.appendChild(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(url), 1500)
}

export function EdgelessCanvas(props: EdgelessCanvasProps): React.JSX.Element {
  const {
    workspaceId,
    doc,
    databases,
    allDocs,
    background: backgroundProp,
    darkMode,
    focusElementId,
    onDocMutated,
    onOpenDoc,
    onCreateLinkedDoc,
    onUndo,
    onRedo,
    canUndo,
    canRedo,
    presentationRequest,
    onSwitchToPageMode,
    renderNoteEditor,
    renderDatabase,
  } = props

  const stageRef = React.useRef<HTMLDivElement>(null)
  const [stageSize, setStageSize] = React.useState({ w: 1200, h: 760 })

  // Optimistic local mirror of doc.elements for silky 60fps interaction
  const [elementsMap, setElementsMap] = React.useState<Record<ElementId, EdgelessElement>>(
    () => doc.elements,
  )
  const elementsMapRef = React.useRef(elementsMap)
  elementsMapRef.current = elementsMap

  // Track in-flight commits so stale doc props don't clobber active drags
  const dragRef = React.useRef<DragSession | null>(null)
  const inFlightCommitsRef = React.useRef(0)

  React.useEffect(() => {
    if (!dragRef.current && inFlightCommitsRef.current === 0) {
      setElementsMap(doc.elements)
    }
  }, [doc.id, doc.revision, doc.elements])

  // Viewport & smooth camera transition state
  const [viewport, setViewport] = React.useState<Viewport>(() => ({
    x: Number.isFinite(doc.viewport?.x) ? doc.viewport.x : 0,
    y: Number.isFinite(doc.viewport?.y) ? doc.viewport.y : 0,
    zoom: Number.isFinite(doc.viewport?.zoom) && doc.viewport.zoom > 0 ? doc.viewport.zoom : 1,
  }))
  const viewportRef = React.useRef(viewport)
  viewportRef.current = viewport
  const [cameraAnimating, setCameraAnimating] = React.useState(false)
  const prevDocIdRef = React.useRef(doc.id)

  React.useEffect(() => {
    if (prevDocIdRef.current !== doc.id) {
      prevDocIdRef.current = doc.id
      setElementsMap(doc.elements)
      setSelectedIds(new Set())
      setEditingElementId(null)
      setSelectedMindmapNode(null)
      setEditingMindmapNode(null)
      setViewport({
        x: Number.isFinite(doc.viewport?.x) ? doc.viewport.x : 0,
        y: Number.isFinite(doc.viewport?.y) ? doc.viewport.y : 0,
        zoom: Number.isFinite(doc.viewport?.zoom) && doc.viewport.zoom > 0 ? doc.viewport.zoom : 1,
      })
    }
  }, [doc.id, doc.elements, doc.viewport])

  // Surface background & canvas UI toggles
  const [localBackground, setLocalBackground] = React.useState<EdgelessBackground>(backgroundProp)
  React.useEffect(() => {
    setLocalBackground(backgroundProp)
  }, [backgroundProp])

  const [snapToGrid, setSnapToGrid] = React.useState(false)
  const [showMinimap, setShowMinimap] = React.useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= 768 : true,
  )

  // Tools & defaults
  const [activeTool, setActiveTool] = React.useState<EdgelessTool>("select")
  const [spacePressed, setSpacePressed] = React.useState(false)
  const [defaults, setDefaults] = React.useState<ToolDefaults>(DEFAULT_TOOL_DEFAULTS)

  // Selection, hover, inline editing, overlays
  const [selectedIds, setSelectedIds] = React.useState<Set<ElementId>>(() => new Set())
  const [hoveredId, setHoveredId] = React.useState<ElementId | null>(null)
  const [editingElementId, setEditingElementId] = React.useState<ElementId | null>(null)
  const [selectedMindmapNode, setSelectedMindmapNode] = React.useState<{
    elementId: ElementId
    nodeId: string
  } | null>(null)
  const [editingMindmapNode, setEditingMindmapNode] = React.useState<{
    elementId: ElementId
    nodeId: string
  } | null>(null)
  const [reparentDrag, setReparentDrag] = React.useState<{
    elementId: ElementId
    sourceNodeId: string
    hoverTargetNodeId: string | null
  } | null>(null)
  const reparentDragRef = React.useRef(reparentDrag)
  reparentDragRef.current = reparentDrag

  const [marquee, setMarquee] = React.useState<MarqueeRect | null>(null)
  const [smartGuides, setSmartGuides] = React.useState<SmartGuide[]>([])
  const [draftConnector, setDraftConnector] = React.useState<DraftConnector | null>(null)
  const draftConnectorRef = React.useRef(draftConnector)
  draftConnectorRef.current = draftConnector

  const [draftBrush, setDraftBrush] = React.useState<DraftBrush | null>(null)
  const draftBrushRef = React.useRef(draftBrush)
  draftBrushRef.current = draftBrush

  const [eraserCursor, setEraserCursor] = React.useState<{
    sx: number
    sy: number
    radiusPx: number
  } | null>(null)

  const [presentationOpen, setPresentationOpen] = React.useState(false)
  const [mindmapImportOpen, setMindmapImportOpen] = React.useState(false)

  // Multi-touch gesture tracking (2-finger pan & pinch zoom)
  const touchPointersRef = React.useRef<Map<number, { x: number; y: number }>>(new Map())
  const pinchStateRef = React.useRef<{
    startDist: number
    startMid: [number, number]
    startViewport: Viewport
  } | null>(null)

  // Stage ResizeObserver
  React.useEffect(() => {
    const el = stageRef.current
    if (!el) return
    const update = () => {
      const r = el.getBoundingClientRect()
      if (r.width > 0 && r.height > 0) {
        setStageSize({ w: r.width, h: r.height })
      }
    }
    update()
    const obs = new ResizeObserver(update)
    obs.observe(el)
    return () => obs.disconnect()
  }, [])

  // Debounced viewport persistence to Rust backend
  const viewportSaveTimerRef = React.useRef<ReturnType<typeof setTimeout> | null>(null)
  const scheduleViewportSave = React.useCallback(
    (next: Viewport) => {
      if (viewportSaveTimerRef.current) clearTimeout(viewportSaveTimerRef.current)
      viewportSaveTimerRef.current = setTimeout(() => {
        rpcExpect(
          {
            op: "updateViewport",
            params: { workspaceId, docId: doc.id, viewport: next },
          },
          "viewport",
        ).catch(() => {
          // Non-fatal viewport persistence failure
        })
      }, 280)
    },
    [workspaceId, doc.id],
  )

  React.useEffect(
    () => () => {
      if (viewportSaveTimerRef.current) clearTimeout(viewportSaveTimerRef.current)
    },
    [],
  )

  const applyViewport = React.useCallback(
    (next: Viewport, animate = false) => {
      const safe: Viewport = {
        x: Number.isFinite(next.x) ? next.x : 0,
        y: Number.isFinite(next.y) ? next.y : 0,
        zoom: clamp(Number.isFinite(next.zoom) ? next.zoom : 1, MIN_ZOOM, MAX_ZOOM),
      }
      if (animate) {
        setCameraAnimating(true)
        setTimeout(() => setCameraAnimating(false), 380)
      }
      setViewport(safe)
      scheduleViewportSave(safe)
    },
    [scheduleViewportSave],
  )

  // Focus specific element when `focusElementId` prop updates
  const lastFocusedRef = React.useRef<string | null>(null)
  React.useEffect(() => {
    if (!focusElementId || focusElementId === lastFocusedRef.current) return
    const target = elementsMapRef.current[focusElementId]
    if (!target) return
    lastFocusedRef.current = focusElementId
    const nextVp = fitBoundsInViewport(elementBounds(target), stageSize.w, stageSize.h, 110)
    applyViewport(nextVp, true)
    setSelectedIds(new Set([focusElementId]))
  }, [focusElementId, stageSize.w, stageSize.h, applyViewport, elementsMap])

  // Trigger Presentation Mode whenever `presentationRequest` increments
  const lastPresReqRef = React.useRef(presentationRequest ?? 0)
  React.useEffect(() => {
    if (
      presentationRequest !== undefined &&
      presentationRequest > 0 &&
      presentationRequest !== lastPresReqRef.current
    ) {
      lastPresReqRef.current = presentationRequest
      setPresentationOpen(true)
    }
  }, [presentationRequest])

  // Derived element collections
  const elementsList = React.useMemo(() => Object.values(elementsMap), [elementsMap])
  const selectedElements = React.useMemo(
    () => elementsList.filter((e) => selectedIds.has(e.id)),
    [elementsList, selectedIds],
  )
  const selectionBounds = React.useMemo(
    () => combinedBounds(selectedElements),
    [selectedElements],
  )
  const presentationFrames = React.useMemo(
    () => orderedPresentationFrames(elementsList),
    [elementsList],
  )

  const maxZIndex = React.useCallback(() => {
    let max = 10
    for (const el of Object.values(elementsMapRef.current)) {
      if (el.zIndex > max) max = el.zIndex
    }
    return max
  }, [])

  // Helper: Refresh authoritative Doc from Rust engine and notify parent
  const refreshDocFromEngine = React.useCallback(
    async (nextDatabases?: Record<string, DatabaseModel>) => {
      try {
        const res = await rpcExpect(
          { op: "getDoc", params: { workspaceId, docId: doc.id } },
          "doc",
        )
        if (!dragRef.current) {
          setElementsMap(res.value.elements)
        }
        onDocMutated(res.value, nextDatabases)
      } catch (err) {
        console.error("Failed to refresh doc after canvas mutation:", err)
      }
    },
    [workspaceId, doc.id, onDocMutated],
  )

  const runCommit = React.useCallback(
    async (task: () => Promise<void>, nextDatabases?: Record<string, DatabaseModel>) => {
      inFlightCommitsRef.current += 1
      try {
        await task()
        await refreshDocFromEngine(nextDatabases)
      } catch (err) {
        const msg = err instanceof Error ? err.message : "Canvas mutation failed"
        toast.error(msg)
        await refreshDocFromEngine()
      } finally {
        inFlightCommitsRef.current = Math.max(0, inFlightCommitsRef.current - 1)
      }
    },
    [refreshDocFromEngine],
  )

  const persistElement = React.useCallback(
    (el: EdgelessElement) => {
      setElementsMap((prev) => ({ ...prev, [el.id]: el }))
      void runCommit(async () => {
        await rpcExpect(
          { op: "upsertElement", params: { workspaceId, docId: doc.id, element: el } },
          "element",
        )
      })
    },
    [workspaceId, doc.id, runCommit],
  )

  const persistElementsBatch = React.useCallback(
    (els: EdgelessElement[]) => {
      if (els.length === 0) return
      setElementsMap((prev) => {
        const next = { ...prev }
        for (const e of els) next[e.id] = e
        return next
      })
      void runCommit(async () => {
        await rpcExpect(
          { op: "batchUpsertElements", params: { workspaceId, docId: doc.id, elements: els } },
          "elements",
        )
      })
    },
    [workspaceId, doc.id, runCommit],
  )

  const deleteElementsByIds = React.useCallback(
    (ids: ElementId[]) => {
      if (ids.length === 0) return
      // Also include child elements if deleting a Group
      const expanded = new Set<ElementId>(ids)
      for (const id of ids) {
        const el = elementsMapRef.current[id]
        if (el?.kind.type === "group") {
          for (const cid of el.kind.childIds) expanded.add(cid)
        }
      }
      const list = Array.from(expanded)
      setElementsMap((prev) => {
        const next = { ...prev }
        for (const id of list) delete next[id]
        return next
      })
      setSelectedIds((prev) => {
        const next = new Set(prev)
        for (const id of list) next.delete(id)
        return next
      })
      void runCommit(async () => {
        await rpcExpect(
          { op: "deleteElements", params: { workspaceId, docId: doc.id, elementIds: list } },
          "count",
        )
      })
    },
    [workspaceId, doc.id, runCommit],
  )

  // Surface background switcher (updates local immediately + persists workspace settings)
  const handleChangeBackground = React.useCallback(
    (bg: EdgelessBackground) => {
      setLocalBackground(bg)
      rpcExpect({ op: "getWorkspace", params: { workspaceId } }, "workspace")
        .then((ws) =>
          rpcExpect(
            {
              op: "updateWorkspaceSettings",
              params: {
                workspaceId,
                settings: { ...ws.value.settings, edgelessBackground: bg },
              },
            },
            "workspace",
          ),
        )
        .catch(() => {
          // Safe fallback if workspace settings couldn't be updated
        })
    },
    [workspaceId],
  )

  // Helper to build a fresh element shell
  const makeShell = React.useCallback(
    (xywh: XYWH, kind: EdgelessElement["kind"], zOverride?: number): EdgelessElement => {
      const now = new Date().toISOString()
      return {
        id: createId(),
        xywh,
        rotate: 0,
        zIndex: zOverride ?? maxZIndex() + 1,
        locked: false,
        opacity: 1,
        groupId: null,
        frameId: null,
        kind,
        createdAt: now,
        updatedAt: now,
      }
    },
    [maxZIndex],
  )

  // Mutate a single element via updater callback
  const handleMutateElement = React.useCallback(
    (elementId: string, updater: (el: EdgelessElement) => EdgelessElement) => {
      const existing = elementsMapRef.current[elementId]
      if (!existing) return
      let updated = updater(existing)

      // Keep mindmap bounds in sync immediately when layout or style changes
      if (updated.kind.type === "mindmap") {
        const laid = layoutMindmap(
          updated.kind.root,
          [updated.xywh.x, updated.xywh.y],
          updated.kind.layout,
          updated.kind.style,
        )
        updated = { ...updated, xywh: laid.bounds }
      }

      // Sync NoteCard showInPage & stock to backing noteContainer block if present
      if (
        updated.kind.type === "noteCard" &&
        existing.kind.type === "noteCard" &&
        (updated.kind.showInPage !== existing.kind.showInPage ||
          updated.kind.stock !== existing.kind.stock)
      ) {
        const block = doc.blocks[updated.kind.blockId]
        if (block && block.kind.type === "noteContainer") {
          const nextBlockKind = {
            ...block.kind,
            showInPage: updated.kind.showInPage,
            paperStock: updated.kind.stock,
          }
          void rpcExpect(
            {
              op: "updateBlock",
              params: {
                workspaceId,
                docId: doc.id,
                blockId: block.id,
                kind: nextBlockKind,
              },
            },
            "block",
          ).catch(() => {})
        }
      }

      persistElement(updated)
    },
    [doc.blocks, doc.id, workspaceId, persistElement],
  )

  // ---------------------------------------------------------------------------
  // Mindmap Operations
  // ---------------------------------------------------------------------------

  const mutateMindmapTree = React.useCallback(
    (
      elementId: ElementId,
      fn: (root: MindmapNode) => { root: MindmapNode; focusNodeId?: string | null },
    ) => {
      const el = elementsMapRef.current[elementId]
      if (!el || el.kind.type !== "mindmap") return
      const { root, focusNodeId } = fn(el.kind.root)
      const laid = layoutMindmap(root, [el.xywh.x, el.xywh.y], el.kind.layout, el.kind.style)
      const nextEl: EdgelessElement = {
        ...el,
        xywh: laid.bounds,
        kind: { ...el.kind, root },
      }
      persistElement(nextEl)
      if (focusNodeId) {
        setSelectedMindmapNode({ elementId, nodeId: focusNodeId })
        setEditingMindmapNode({ elementId, nodeId: focusNodeId })
      }
    },
    [persistElement],
  )

  const handleMindmapAddChild = React.useCallback(
    (elementId: ElementId) => {
      const el = elementsMapRef.current[elementId]
      if (!el || el.kind.type !== "mindmap") return
      const targetNodeId =
        selectedMindmapNode?.elementId === elementId
          ? selectedMindmapNode.nodeId
          : el.kind.root.id
      mutateMindmapTree(elementId, (root) => {
        const res = addMindmapChild(root, targetNodeId, "New Idea")
        return { root: res.root, focusNodeId: res.createdId }
      })
    },
    [selectedMindmapNode, mutateMindmapTree],
  )

  const handleMindmapAddSibling = React.useCallback(
    (elementId: ElementId) => {
      const el = elementsMapRef.current[elementId]
      if (!el || el.kind.type !== "mindmap") return
      const targetNodeId =
        selectedMindmapNode?.elementId === elementId
          ? selectedMindmapNode.nodeId
          : el.kind.root.id
      mutateMindmapTree(elementId, (root) => {
        const res = addMindmapSibling(root, targetNodeId, "New Branch")
        return { root: res.root, focusNodeId: res.createdId }
      })
    },
    [selectedMindmapNode, mutateMindmapTree],
  )

  const handleMindmapAutoLayout = React.useCallback(
    (elementId: ElementId) => {
      const el = elementsMapRef.current[elementId]
      if (!el || el.kind.type !== "mindmap") return
      const laid = layoutMindmap(
        el.kind.root,
        [el.xywh.x, el.xywh.y],
        el.kind.layout,
        el.kind.style,
      )
      persistElement({ ...el, xywh: laid.bounds })
    },
    [persistElement],
  )

  const handleImportMindmap = React.useCallback(
    (opts: {
      root: MindmapNode
      layout: MindmapLayout
      style: MindmapStyle
      replaceSelected: boolean
    }) => {
      const singleSel = selectedElements.length === 1 ? selectedElements[0] : null
      if (opts.replaceSelected && singleSel && singleSel.kind.type === "mindmap") {
        const laid = layoutMindmap(
          opts.root,
          [singleSel.xywh.x, singleSel.xywh.y],
          opts.layout,
          opts.style,
        )
        const updated: EdgelessElement = {
          ...singleSel,
          xywh: laid.bounds,
          kind: {
            type: "mindmap",
            layout: opts.layout,
            style: opts.style,
            root: opts.root,
          },
        }
        persistElement(updated)
        toast.success("Updated mindmap from outline")
        return
      }
      const center = screenToWorld(stageSize.w * 0.5, stageSize.h * 0.5, viewportRef.current)
      const laid = layoutMindmap(opts.root, [center[0] - 180, center[1] - 100], opts.layout, opts.style)
      const el = makeShell(laid.bounds, {
        type: "mindmap",
        layout: opts.layout,
        style: opts.style,
        root: opts.root,
      })
      persistElement(el)
      setSelectedIds(new Set([el.id]))
      setSelectedMindmapNode({ elementId: el.id, nodeId: opts.root.id })
      setActiveTool("select")
      toast.success("Imported mindmap onto whiteboard")
    },
    [selectedElements, stageSize.w, stageSize.h, makeShell, persistElement],
  )

  // ---------------------------------------------------------------------------
  // Note Card, Frame Portal, Media, Database, Doc Embeds
  // ---------------------------------------------------------------------------

  const createNoteCardAt = React.useCallback(
    (wx: number, wy: number) => {
      void runCommit(async () => {
        const noteBlockRes = await rpcExpect(
          {
            op: "insertBlock",
            params: {
              workspaceId,
              docId: doc.id,
              kind: {
                type: "noteContainer",
                title: "Whiteboard Note",
                paperStock: defaults.noteStock,
                showInPage: true,
              },
              content: [{ text: "Whiteboard Note", marks: {} }],
            },
          },
          "block",
        )
        await rpcExpect(
          {
            op: "insertBlock",
            params: {
              workspaceId,
              docId: doc.id,
              parentId: noteBlockRes.value.id,
              kind: { type: "paragraph" },
              content: [{ text: "Start writing notes here...", marks: {} }],
            },
          },
          "block",
        )
        const noteEl = makeShell(
          { x: wx - 150, y: wy - 100, w: 320, h: 220 },
          {
            type: "noteCard",
            blockId: noteBlockRes.value.id,
            stock: defaults.noteStock,
            showInPage: true,
            collapsed: false,
          },
        )
        await rpcExpect(
          { op: "upsertElement", params: { workspaceId, docId: doc.id, element: noteEl } },
          "element",
        )
        setSelectedIds(new Set([noteEl.id]))
        setActiveTool("select")
      })
    },
    [workspaceId, doc.id, defaults.noteStock, makeShell, runCommit],
  )

  const handleInsertFramePortal = React.useCallback(
    (frameId: ElementId) => {
      const frame = elementsMapRef.current[frameId]
      const caption =
        frame && frame.kind.type === "frame"
          ? `Portal → ${frame.kind.title}`
          : "Canvas Frame Portal"
      void runCommit(async () => {
        await rpcExpect(
          {
            op: "insertBlock",
            params: {
              workspaceId,
              docId: doc.id,
              kind: { type: "surfaceRef", targetElementId: frameId, caption },
              content: [],
            },
          },
          "block",
        )
        toast.success(`Inserted "${caption}" into Page Mode`)
      })
    },
    [workspaceId, doc.id, runCommit],
  )

  const handleUploadImage = React.useCallback(
    (file: File) => {
      const center = screenToWorld(stageSize.w * 0.5, stageSize.h * 0.5, viewportRef.current)
      void runCommit(async () => {
        const blobMeta = await uploadBlob(workspaceId, file)
        const blockRes = await rpcExpect(
          {
            op: "insertBlock",
            params: {
              workspaceId,
              docId: doc.id,
              kind: {
                type: "image",
                blobHash: blobMeta.hash,
                caption: file.name,
                width: 340,
                height: 260,
                rotation: 0,
              },
              content: [],
            },
          },
          "block",
        )
        const el = makeShell(
          { x: center[0] - 170, y: center[1] - 130, w: 340, h: 260 },
          { type: "mediaEmbed", blockId: blockRes.value.id },
        )
        await rpcExpect(
          { op: "upsertElement", params: { workspaceId, docId: doc.id, element: el } },
          "element",
        )
        setSelectedIds(new Set([el.id]))
        setActiveTool("select")
        toast.success(`Added image "${file.name}"`)
      })
    },
    [workspaceId, doc.id, stageSize.w, stageSize.h, makeShell, runCommit],
  )

  const handleEmbedDatabase = React.useCallback(
    (existingDatabaseId?: string) => {
      const center = screenToWorld(stageSize.w * 0.5, stageSize.h * 0.5, viewportRef.current)
      void (async () => {
        let targetDbId = existingDatabaseId
        let nextDbs: Record<string, DatabaseModel> | undefined
        if (!targetDbId) {
          const created = await rpcExpect(
            {
              op: "createDatabase",
              params: { workspaceId, docId: doc.id, title: "Whiteboard Table" },
            },
            "database",
          )
          targetDbId = created.value.id
          nextDbs = { ...databases, [created.value.id]: created.value }
        }
        await runCommit(async () => {
          const blockRes = await rpcExpect(
            {
              op: "insertBlock",
              params: {
                workspaceId,
                docId: doc.id,
                kind: { type: "database", databaseId: targetDbId },
                content: [],
              },
            },
            "block",
          )
          const el = makeShell(
            { x: center[0] - 260, y: center[1] - 160, w: 520, h: 320 },
            { type: "mediaEmbed", blockId: blockRes.value.id },
          )
          await rpcExpect(
            { op: "upsertElement", params: { workspaceId, docId: doc.id, element: el } },
            "element",
          )
          setSelectedIds(new Set([el.id]))
          setActiveTool("select")
          toast.success("Embedded database on canvas")
        }, nextDbs)
      })()
    },
    [workspaceId, doc.id, databases, stageSize.w, stageSize.h, makeShell, runCommit],
  )

  const handleEmbedLinkedDoc = React.useCallback(
    (targetDocId: string) => {
      const center = screenToWorld(stageSize.w * 0.5, stageSize.h * 0.5, viewportRef.current)
      void runCommit(async () => {
        const blockRes = await rpcExpect(
          {
            op: "insertBlock",
            params: {
              workspaceId,
              docId: doc.id,
              kind: { type: "embedDoc", targetDocId, style: "card" },
              content: [],
            },
          },
          "block",
        )
        const el = makeShell(
          { x: center[0] - 150, y: center[1] - 90, w: 300, h: 180 },
          { type: "mediaEmbed", blockId: blockRes.value.id },
        )
        await rpcExpect(
          { op: "upsertElement", params: { workspaceId, docId: doc.id, element: el } },
          "element",
        )
        setSelectedIds(new Set([el.id]))
        setActiveTool("select")
        toast.success("Embedded linked document card")
      })
    },
    [workspaceId, doc.id, stageSize.w, stageSize.h, makeShell, runCommit],
  )

  const handleCreateAndEmbedDoc = React.useCallback(() => {
    void (async () => {
      try {
        const created = await onCreateLinkedDoc(`${doc.meta.title || "Whiteboard"} Sub-Doc`)
        handleEmbedLinkedDoc(created.id)
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to create linked doc")
      }
    })()
  }, [onCreateLinkedDoc, doc.meta.title, handleEmbedLinkedDoc])

  // ---------------------------------------------------------------------------
  // Group, Align, Z-Order, Lock, Duplicate, Route Connector, Export SVG / PNG
  // ---------------------------------------------------------------------------

  const handleGroup = React.useCallback(() => {
    const ids = Array.from(selectedIds)
    if (ids.length < 2) return
    void runCommit(async () => {
      const res = await rpcExpect(
        { op: "groupElements", params: { workspaceId, docId: doc.id, elementIds: ids } },
        "element",
      )
      setSelectedIds(new Set([res.value.id]))
    })
  }, [selectedIds, workspaceId, doc.id, runCommit])

  const handleUngroup = React.useCallback(
    (groupId: string) => {
      void runCommit(async () => {
        const res = await rpcExpect(
          { op: "ungroupElement", params: { workspaceId, docId: doc.id, groupId } },
          "elements",
        )
        setSelectedIds(new Set(res.value.map((e) => e.id)))
      })
    },
    [workspaceId, doc.id, runCommit],
  )

  const handleAlign = React.useCallback(
    (alignment: CanvasAlignment) => {
      const ids = Array.from(selectedIds)
      if (ids.length < 2) return
      void runCommit(async () => {
        await rpcExpect(
          {
            op: "alignElements",
            params: { workspaceId, docId: doc.id, elementIds: ids, alignment },
          },
          "elements",
        )
      })
    },
    [selectedIds, workspaceId, doc.id, runCommit],
  )

  const handleReorder = React.useCallback(
    (action: ZOrderAction) => {
      const ids = Array.from(selectedIds)
      if (ids.length === 0) return
      void runCommit(async () => {
        await rpcExpect(
          {
            op: "reorderElements",
            params: { workspaceId, docId: doc.id, elementIds: ids, action },
          },
          "elements",
        )
      })
    },
    [selectedIds, workspaceId, doc.id, runCommit],
  )

  const handleToggleLock = React.useCallback(() => {
    const sel = selectedElements
    if (sel.length === 0) return
    const nextLocked = !sel.every((e) => e.locked)
    const updated = sel.map((e) => ({ ...e, locked: nextLocked }))
    persistElementsBatch(updated)
  }, [selectedElements, persistElementsBatch])

  const handleDuplicate = React.useCallback(() => {
    if (selectedElements.length === 0) return
    const clones: EdgelessElement[] = []
    let z = maxZIndex() + 1
    for (const src of selectedElements) {
      if (src.kind.type === "group") continue
      const clone: EdgelessElement = {
        ...src,
        id: createId(),
        xywh: { ...src.xywh, x: src.xywh.x + 28, y: src.xywh.y + 28 },
        zIndex: z++,
        groupId: null,
        frameId: null,
        kind:
          src.kind.type === "brush" || src.kind.type === "highlighter"
            ? {
                ...src.kind,
                points: src.kind.points.map(([x, y, p]) => [x + 28, y + 28, p] as [number, number, number]),
              }
            : src.kind,
        createdAt: new Date().toISOString(),
        updatedAt: new Date().toISOString(),
      }
      clones.push(clone)
    }
    if (clones.length > 0) {
      persistElementsBatch(clones)
      setSelectedIds(new Set(clones.map((c) => c.id)))
    }
  }, [selectedElements, maxZIndex, persistElementsBatch])

  const handleRouteConnector = React.useCallback(
    (elementId: ElementId) => {
      void runCommit(async () => {
        await rpcExpect(
          { op: "routeConnector", params: { workspaceId, docId: doc.id, elementId } },
          "element",
        )
      })
    },
    [workspaceId, doc.id, runCommit],
  )

  const handleExportSvg = React.useCallback(
    async (frameId?: ElementId) => {
      try {
        const res = await rpcExpect(
          {
            op: "exportCanvasSvg",
            params: { workspaceId, docId: doc.id, frameId: frameId ?? null },
          },
          "exportedFile",
        )
        const svgContent = res.value.contentUtf8 ?? ""
        if (!svgContent) {
          toast.error("SVG export returned empty content")
          return
        }
        const blob = new Blob([svgContent], { type: "image/svg+xml;charset=utf-8" })
        triggerFileDownload(blob, res.value.filename || "whiteboard.svg")
        toast.success(`Exported ${res.value.filename}`)
      } catch (err) {
        toast.error(err instanceof Error ? err.message : "Failed to export SVG")
      }
    },
    [workspaceId, doc.id],
  )

  const handleExportPng = React.useCallback(async () => {
    try {
      const res = await rpcExpect(
        { op: "exportCanvasSvg", params: { workspaceId, docId: doc.id, frameId: null } },
        "exportedFile",
      )
      const svgContent = res.value.contentUtf8 ?? ""
      if (!svgContent) {
        toast.error("PNG export failed: empty SVG")
        return
      }
      const vbMatch = /viewBox="([\d.-]+)\s+([\d.-]+)\s+([\d.]+)\s+([\d.]+)"/.exec(svgContent)
      const w = vbMatch ? Math.max(320, Math.round(Number(vbMatch[3]))) : 1280
      const h = vbMatch ? Math.max(240, Math.round(Number(vbMatch[4]))) : 720
      const dataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgContent)}`
      const pngDataUrl = await svgToPngDataUrl(dataUrl, w, h, 2)
      if (!pngDataUrl) {
        toast.error("Could not rasterize SVG to PNG")
        return
      }
      const response = await fetch(pngDataUrl)
      const pngBlob = await response.blob()
      const pngName = (res.value.filename || "whiteboard.svg").replace(/\.svg$/i, ".png")
      triggerFileDownload(pngBlob, pngName)
      toast.success(`Exported ${pngName}`)
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to export PNG")
    }
  }, [workspaceId, doc.id])

  // ---------------------------------------------------------------------------
  // Zoom & Fit Controls
  // ---------------------------------------------------------------------------

  const zoomAtCenter = React.useCallback(
    (factor: number) => {
      const cur = viewportRef.current
      const next = zoomAroundScreenPoint(cur, cur.zoom * factor, stageSize.w * 0.5, stageSize.h * 0.5)
      applyViewport(next)
    },
    [stageSize.w, stageSize.h, applyViewport],
  )

  const handleFitScreen = React.useCallback(() => {
    const b = combinedBounds(Object.values(elementsMapRef.current))
    if (!b) {
      applyViewport({ x: 0, y: 0, zoom: 1 }, true)
      return
    }
    applyViewport(fitBoundsInViewport(b, stageSize.w, stageSize.h, 88), true)
  }, [stageSize.w, stageSize.h, applyViewport])

  const handleFitSelection = React.useCallback(() => {
    if (!selectionBounds) return
    applyViewport(fitBoundsInViewport(selectionBounds, stageSize.w, stageSize.h, 96), true)
  }, [selectionBounds, stageSize.w, stageSize.h, applyViewport])

  // ---------------------------------------------------------------------------
  // Keyboard Shortcuts
  // ---------------------------------------------------------------------------

  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (presentationOpen || mindmapImportOpen) return
      if (isEditableEventTarget(e.target)) return

      const mod = e.metaKey || e.ctrlKey
      const key = e.key.toLowerCase()

      if (e.code === "Space" && !e.repeat) {
        e.preventDefault()
        setSpacePressed(true)
        return
      }

      if (mod && key === "z") {
        e.preventDefault()
        if (e.shiftKey) void onRedo()
        else void onUndo()
        return
      }
      if (mod && key === "y") {
        e.preventDefault()
        void onRedo()
        return
      }
      if (mod && key === "g") {
        e.preventDefault()
        if (e.shiftKey) {
          const single = selectedElements.length === 1 ? selectedElements[0] : null
          if (single?.kind.type === "group") handleUngroup(single.id)
        } else {
          handleGroup()
        }
        return
      }
      if (mod && key === "d") {
        e.preventDefault()
        handleDuplicate()
        return
      }
      if (mod && key === "a") {
        e.preventDefault()
        setSelectedIds(new Set(Object.keys(elementsMapRef.current)))
        return
      }

      // Mindmap Tab / Enter / Delete shortcuts when a mindmap node is selected
      if (selectedMindmapNode && elementsMapRef.current[selectedMindmapNode.elementId]?.kind.type === "mindmap") {
        if (e.key === "Tab") {
          e.preventDefault()
          handleMindmapAddChild(selectedMindmapNode.elementId)
          return
        }
        if (e.key === "Enter") {
          e.preventDefault()
          handleMindmapAddSibling(selectedMindmapNode.elementId)
          return
        }
        if (e.key === "Backspace" || e.key === "Delete") {
          const mm = elementsMapRef.current[selectedMindmapNode.elementId]
          if (mm && mm.kind.type === "mindmap" && selectedMindmapNode.nodeId !== mm.kind.root.id) {
            e.preventDefault()
            mutateMindmapTree(mm.id, (root) => {
              const res = deleteMindmapNode(root, selectedMindmapNode.nodeId)
              return { root: res.root }
            })
            setSelectedMindmapNode({ elementId: mm.id, nodeId: mm.kind.root.id })
            return
          }
        }
      }

      if (e.key === "Backspace" || e.key === "Delete") {
        if (selectedIds.size > 0) {
          e.preventDefault()
          deleteElementsByIds(Array.from(selectedIds))
        }
        return
      }

      if (e.key === "Escape") {
        setEditingElementId(null)
        setEditingMindmapNode(null)
        setSelectedIds(new Set())
        setSelectedMindmapNode(null)
        setActiveTool("select")
        return
      }

      if (e.shiftKey && e.key === "!") {
        e.preventDefault()
        handleFitScreen()
        return
      }
      if (e.shiftKey && e.key === "@") {
        e.preventDefault()
        handleFitSelection()
        return
      }

      if (!mod && !e.altKey) {
        if (key === "v") setActiveTool("select")
        else if (key === "h") setActiveTool("hand")
        else if (key === "n") setActiveTool("note")
        else if (key === "t") setActiveTool("text")
        else if (key === "s") setActiveTool("shape")
        else if (key === "c") setActiveTool("connector")
        else if (key === "p") setActiveTool("brush")
        else if (key === "e") setActiveTool("eraser")
        else if (key === "m") setActiveTool("mindmap")
        else if (key === "f") setActiveTool("frame")
        else if (e.key === "=" || e.key === "+") zoomAtCenter(1.18)
        else if (e.key === "-") zoomAtCenter(1 / 1.18)
        else if (e.key === "0") {
          const cur = viewportRef.current
          applyViewport(zoomAroundScreenPoint(cur, 1, stageSize.w * 0.5, stageSize.h * 0.5), true)
        }
      }
    }

    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") setSpacePressed(false)
    }

    window.addEventListener("keydown", onKeyDown)
    window.addEventListener("keyup", onKeyUp)
    return () => {
      window.removeEventListener("keydown", onKeyDown)
      window.removeEventListener("keyup", onKeyUp)
    }
  }, [
    presentationOpen,
    mindmapImportOpen,
    onUndo,
    onRedo,
    selectedElements,
    selectedIds,
    selectedMindmapNode,
    handleGroup,
    handleUngroup,
    handleDuplicate,
    handleMindmapAddChild,
    handleMindmapAddSibling,
    mutateMindmapTree,
    deleteElementsByIds,
    handleFitScreen,
    handleFitSelection,
    zoomAtCenter,
    applyViewport,
    stageSize.w,
    stageSize.h,
  ])

  // ---------------------------------------------------------------------------
  // Wheel Zoom (centered at cursor)
  // ---------------------------------------------------------------------------

  const handleWheel = React.useCallback(
    (e: React.WheelEvent<HTMLDivElement>) => {
      // Allow native scrolling inside NoteCard/Database scrollable containers unless Ctrl/Meta pinch
      if (!e.ctrlKey && !e.metaKey && e.target instanceof HTMLElement) {
        let cur: HTMLElement | null = e.target
        while (cur && cur !== stageRef.current) {
          if (cur.scrollHeight > cur.clientHeight + 4) {
            const overflowY = window.getComputedStyle(cur).overflowY
            if (overflowY === "auto" || overflowY === "scroll") return
          }
          cur = cur.parentElement
        }
      }

      e.preventDefault()
      const rect = stageRef.current?.getBoundingClientRect()
      if (!rect) return
      const sx = e.clientX - rect.left
      const sy = e.clientY - rect.top
      const cur = viewportRef.current
      const zoomIntensity = e.ctrlKey || e.metaKey ? 0.0085 : 0.0018
      const factor = Math.exp(-e.deltaY * zoomIntensity)
      applyViewport(zoomAroundScreenPoint(cur, cur.zoom * factor, sx, sy))
    },
    [applyViewport],
  )

  // Helper: Find closest magnetic anchor port on any connectable element near a world point
  const findSnapPort = React.useCallback(
    (
      worldPt: [number, number],
      excludeId: ElementId | null,
    ): { elementId: ElementId; anchor: [number, number] } | null => {
      const snapRadius = 26 / viewportRef.current.zoom
      let best: { elementId: ElementId; anchor: [number, number]; dist: number } | null = null

      for (const el of Object.values(elementsMapRef.current)) {
        if (
          el.id === excludeId ||
          el.kind.type === "frame" ||
          el.kind.type === "group" ||
          el.kind.type === "connector" ||
          el.kind.type === "brush" ||
          el.kind.type === "highlighter"
        ) {
          continue
        }
        for (const port of MAGNETIC_ANCHORS) {
          const pt = getElementAnchorWorldPoint(el, port.anchor)
          const d = Math.hypot(pt[0] - worldPt[0], pt[1] - worldPt[1])
          if (d <= snapRadius && (!best || d < best.dist)) {
            best = { elementId: el.id, anchor: port.anchor, dist: d }
          }
        }
        // Also snap to Auto center if pointer is directly inside element bounds
        const b = elementBounds(el)
        if (
          !best &&
          worldPt[0] >= b.x &&
          worldPt[0] <= b.x + b.w &&
          worldPt[1] >= b.y &&
          worldPt[1] <= b.y + b.h
        ) {
          best = { elementId: el.id, anchor: [0.5, 0.5], dist: snapRadius }
        }
      }
      return best ? { elementId: best.elementId, anchor: best.anchor } : null
    },
    [],
  )

  // ---------------------------------------------------------------------------
  // Stage & Element Pointer Interactions
  // ---------------------------------------------------------------------------

  const getStageWorldPoint = (clientX: number, clientY: number): [number, number] => {
    const rect = stageRef.current?.getBoundingClientRect()
    const sx = rect ? clientX - rect.left : clientX
    const sy = rect ? clientY - rect.top : clientY
    return screenToWorld(sx, sy, viewportRef.current)
  }

  const handleStartConnectorFromPort = React.useCallback(
    (elementId: ElementId, anchor: [number, number], e: React.PointerEvent) => {
      const el = elementsMapRef.current[elementId]
      if (!el) return
      const startPt = getElementAnchorWorldPoint(el, anchor)
      dragRef.current = {
        kind: "connector",
        sourceElementId: elementId,
        sourceAnchor: anchor,
        sourcePoint: startPt,
      }
      setDraftConnector({
        sourceElementId: elementId,
        sourceAnchor: anchor,
        sourcePoint: startPt,
        currentPoint: startPt,
        hoverTargetId: null,
        hoverTargetAnchor: null,
      })
      stageRef.current?.setPointerCapture(e.pointerId)
    },
    [],
  )

  const handleStartMindmapNodeDrag = React.useCallback(
    (elementId: ElementId, nodeId: string, e: React.PointerEvent) => {
      setSelectedIds(new Set([elementId]))
      setSelectedMindmapNode({ elementId, nodeId })
      dragRef.current = {
        kind: "reparentMindmap",
        elementId,
        sourceNodeId: nodeId,
        startClientX: e.clientX,
        startClientY: e.clientY,
        pointerId: e.pointerId,
        captured: false,
        activated: false,
      }
    },
    [],
  )

  const handleElementPointerDown = React.useCallback(
    (el: EdgelessElement, e: React.PointerEvent) => {
      if (e.button === 1 || activeTool === "hand" || spacePressed) {
        // Let stage handle panning
        return
      }
      if (activeTool === "eraser") {
        // Let stage eraser sweep handle stroke erasure
        return
      }
      if (activeTool === "brush" || activeTool === "highlighter") {
        return
      }
      if (activeTool === "connector") {
        e.stopPropagation()
        const worldPt = getStageWorldPoint(e.clientX, e.clientY)
        const snap = findSnapPort(worldPt, null)
        if (snap) {
          handleStartConnectorFromPort(snap.elementId, snap.anchor, e)
        } else {
          handleStartConnectorFromPort(el.id, [0.5, 0.5], e)
        }
        return
      }

      if (activeTool !== "select") return

      e.stopPropagation()

      // Support entering inline edit immediately when pointerdown carries detail === 2
      if (
        e.detail === 2 &&
        !el.locked &&
        (el.kind.type === "stickyNote" ||
          el.kind.type === "edgelessText" ||
          el.kind.type === "shape" ||
          el.kind.type === "connector" ||
          el.kind.type === "frame")
      ) {
        e.preventDefault()
        setSelectedIds(new Set([el.id]))
        setEditingElementId(el.id)
        dragRef.current = null
        return
      }

      setEditingElementId(null)
      setEditingMindmapNode(null)

      // If element belongs to a group, promote click selection to the parent Group
      const targetId =
        el.groupId && elementsMapRef.current[el.groupId] ? el.groupId : el.id

      let nextSelection: Set<ElementId>
      if (e.shiftKey) {
        nextSelection = new Set(selectedIds)
        if (nextSelection.has(targetId)) nextSelection.delete(targetId)
        else nextSelection.add(targetId)
      } else if (selectedIds.has(targetId)) {
        nextSelection = new Set(selectedIds)
      } else {
        nextSelection = new Set([targetId])
      }
      setSelectedIds(nextSelection)
      if (el.kind.type !== "mindmap") setSelectedMindmapNode(null)

      // Locked elements can be selected (to unlock) but not dragged
      const movableRoots = Array.from(nextSelection).filter(
        (id) => elementsMapRef.current[id] && !elementsMapRef.current[id].locked,
      )
      if (movableRoots.length === 0) return

      // Expand moved IDs to include Group children and Frame captured children
      const movedSet = new Set<ElementId>(movableRoots)
      const allEls = Object.values(elementsMapRef.current)
      for (const id of movableRoots) {
        const item = elementsMapRef.current[id]
        if (!item) continue
        if (item.kind.type === "group") {
          for (const cid of item.kind.childIds) movedSet.add(cid)
        } else if (item.kind.type === "frame") {
          for (const cid of frameCapturedElementIds(item, allEls)) movedSet.add(cid)
          for (const other of allEls) {
            if (other.frameId === item.id) movedSet.add(other.id)
          }
        }
      }

      const movedIds = Array.from(movedSet)
      const initialMap: Record<ElementId, XYWH> = {}
      const initialPointsMap: Record<ElementId, [number, number, number][]> = {}
      const initialConnectorMap: Record<
        ElementId,
        { source: ConnectorEndpoint; target: ConnectorEndpoint }
      > = {}
      for (const id of movedIds) {
        const item = elementsMapRef.current[id]
        if (!item) continue
        initialMap[id] = { ...item.xywh }
        if (item.kind.type === "brush" || item.kind.type === "highlighter") {
          initialPointsMap[id] = item.kind.points.map((p) => [p[0], p[1], p[2]])
        } else if (item.kind.type === "connector") {
          initialConnectorMap[id] = {
            source: { ...item.kind.source },
            target: { ...item.kind.target },
          }
        }
      }

      // Defer setPointerCapture until drag exceeds 3px threshold so onDoubleClick fires reliably
      dragRef.current = {
        kind: "move",
        startWorld: getStageWorldPoint(e.clientX, e.clientY),
        startClientX: e.clientX,
        startClientY: e.clientY,
        pointerId: e.pointerId,
        captured: false,
        movedIds,
        initialMap,
        initialPointsMap,
        initialConnectorMap,
        hasMoved: false,
      }
    },
    [
      activeTool,
      spacePressed,
      selectedIds,
      findSnapPort,
      handleStartConnectorFromPort,
    ],
  )

  const handleElementDoubleClick = React.useCallback(
    (el: EdgelessElement, e: React.MouseEvent) => {
      e.stopPropagation()
      if (
        el.kind.type === "stickyNote" ||
        el.kind.type === "edgelessText" ||
        el.kind.type === "shape" ||
        el.kind.type === "connector" ||
        el.kind.type === "frame"
      ) {
        setSelectedIds(new Set([el.id]))
        setEditingElementId(el.id)
      }
    },
    [],
  )

  const handleStartHandleDrag = React.useCallback(
    (handle: TransformHandle, e: React.PointerEvent) => {
      if (!selectionBounds || selectedElements.length === 0) return
      const worldPt = getStageWorldPoint(e.clientX, e.clientY)

      if (handle === "rotate" && selectedElements.length === 1) {
        const target = selectedElements[0]
        const center = rectCenter(normalizeXYWH(target.xywh))
        dragRef.current = {
          kind: "rotate",
          elementId: target.id,
          center,
          startAngle: Math.atan2(worldPt[1] - center[1], worldPt[0] - center[0]),
          initialRotate: target.rotate,
        }
        stageRef.current?.setPointerCapture(e.pointerId)
        return
      }

      if (handle !== "rotate") {
        const ids = selectedElements.map((el) => el.id)
        const initialMap: Record<ElementId, XYWH> = {}
        for (const el of selectedElements) initialMap[el.id] = { ...el.xywh }
        dragRef.current = {
          kind: "resize",
          handle,
          startWorld: worldPt,
          initialBounds: { ...selectionBounds },
          initialMap,
          ids,
        }
        stageRef.current?.setPointerCapture(e.pointerId)
      }
    },
    [selectionBounds, selectedElements],
  )

  const handleStagePointerDown = React.useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      // Track active touch pointers for 2-finger pan + pinch-to-zoom
      if (e.pointerType === "touch") {
        touchPointersRef.current.set(e.pointerId, { x: e.clientX, y: e.clientY })
        if (touchPointersRef.current.size === 2) {
          const pts = Array.from(touchPointersRef.current.values())
          const dist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y)
          const mid: [number, number] = [(pts[0].x + pts[1].x) * 0.5, (pts[0].y + pts[1].y) * 0.5]
          pinchStateRef.current = {
            startDist: Math.max(10, dist),
            startMid: mid,
            startViewport: { ...viewportRef.current },
          }
          dragRef.current = null
          setDraftBrush(null)
          setMarquee(null)
          return
        }
      }

      setEditingElementId(null)
      setEditingMindmapNode(null)

      // Pan mode: Hand tool, Spacebar, or Middle mouse button
      if (e.button === 1 || activeTool === "hand" || spacePressed) {
        dragRef.current = {
          kind: "pan",
          startClientX: e.clientX,
          startClientY: e.clientY,
          startViewport: { ...viewportRef.current },
        }
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (e.button !== 0) return

      const worldPt = getStageWorldPoint(e.clientX, e.clientY)
      const wx = snapToGrid ? snapValue(worldPt[0]) : worldPt[0]
      const wy = snapToGrid ? snapValue(worldPt[1]) : worldPt[1]

      if (activeTool === "select") {
        setSelectedIds(new Set())
        setSelectedMindmapNode(null)
        dragRef.current = { kind: "marquee", startWorld: worldPt }
        setMarquee({ x: worldPt[0], y: worldPt[1], w: 0, h: 0 })
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (activeTool === "note") {
        createNoteCardAt(wx, wy)
        return
      }

      if (activeTool === "sticky") {
        e.preventDefault()
        const el = makeShell(
          { x: wx - 92, y: wy - 80, w: 184, h: 160 },
          {
            type: "stickyNote",
            text: "",
            color: defaults.stickyColor,
            tilted: true,
          },
        )
        persistElement(el)
        setSelectedIds(new Set([el.id]))
        setEditingElementId(el.id)
        setActiveTool("select")
        return
      }

      if (activeTool === "text") {
        e.preventDefault()
        const el = makeShell(
          { x: wx - 10, y: wy - 16, w: 220, h: 48 },
          {
            type: "edgelessText",
            spans: [{ text: "", marks: {} }],
            fontSize: defaults.textFontSize,
            fontFamily: defaults.textFontFamily,
            color: defaults.textColor,
            align: defaults.textAlign,
          },
        )
        persistElement(el)
        setSelectedIds(new Set([el.id]))
        setEditingElementId(el.id)
        setActiveTool("select")
        return
      }

      if (activeTool === "shape") {
        const el = makeShell(
          { x: wx, y: wy, w: 4, h: 4 },
          {
            type: "shape",
            shapeType: defaults.shapeType,
            style: defaults.shapeStyle,
            fill: defaults.shapeFill,
            stroke: defaults.shapeStroke,
            strokeWidth: defaults.shapeStrokeWidth,
            dashed: defaults.shapeDashed,
            text: "",
            fontSize: 15,
            radius: defaults.shapeType === "roundedRect" ? 12 : 0,
          },
        )
        setElementsMap((prev) => ({ ...prev, [el.id]: el }))
        dragRef.current = { kind: "drawShape", startWorld: [wx, wy], elementId: el.id }
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (activeTool === "frame") {
        const nextOrder = presentationFrames.length
        const el = makeShell(
          { x: wx, y: wy, w: 4, h: 4 },
          {
            type: "frame",
            title: `Slide ${nextOrder + 1}`,
            background: "#f8f5ee",
            preset: defaults.framePreset,
            order: nextOrder,
          },
          1,
        )
        setElementsMap((prev) => ({ ...prev, [el.id]: el }))
        dragRef.current = { kind: "drawFrame", startWorld: [wx, wy], elementId: el.id }
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (activeTool === "connector") {
        const snap = findSnapPort(worldPt, null)
        const srcElId = snap ? snap.elementId : null
        const srcAnchor: [number, number] = snap ? snap.anchor : [0.5, 0.5]
        const srcPt =
          snap && elementsMapRef.current[snap.elementId]
            ? getElementAnchorWorldPoint(elementsMapRef.current[snap.elementId], snap.anchor)
            : worldPt
        dragRef.current = {
          kind: "connector",
          sourceElementId: srcElId,
          sourceAnchor: srcAnchor,
          sourcePoint: srcPt,
        }
        setDraftConnector({
          sourceElementId: srcElId,
          sourceAnchor: srcAnchor,
          sourcePoint: srcPt,
          currentPoint: worldPt,
          hoverTargetId: null,
          hoverTargetAnchor: null,
        })
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (activeTool === "brush" || activeTool === "highlighter") {
        const pressure = e.pressure > 0 ? e.pressure : 0.5
        const isHl = activeTool === "highlighter"
        dragRef.current = { kind: "brush", brushKind: activeTool }
        setDraftBrush({
          kind: activeTool,
          penKind: defaults.penKind,
          color: isHl ? defaults.highlighterColor : defaults.brushColor,
          strokeWidth: isHl ? defaults.highlighterWidth : defaults.brushWidth,
          points: [[worldPt[0], worldPt[1], pressure]],
        })
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (activeTool === "eraser") {
        const erasedIds = new Set<ElementId>()
        const radius = 16 / viewportRef.current.zoom
        for (const el of Object.values(elementsMapRef.current)) {
          if (strokeIntersectsCircle(el, worldPt[0], worldPt[1], radius)) {
            erasedIds.add(el.id)
          }
        }
        if (erasedIds.size > 0) {
          setElementsMap((prev) => {
            const next = { ...prev }
            for (const id of erasedIds) delete next[id]
            return next
          })
        }
        dragRef.current = { kind: "eraser", erasedIds }
        e.currentTarget.setPointerCapture(e.pointerId)
        return
      }

      if (activeTool === "mindmap") {
        const root = createStarterMindmapRoot()
        const laid = layoutMindmap(
          root,
          [wx - 180, wy - 80],
          defaults.mindmapLayout,
          defaults.mindmapStyle,
        )
        const el = makeShell(laid.bounds, {
          type: "mindmap",
          layout: defaults.mindmapLayout,
          style: defaults.mindmapStyle,
          root,
        })
        persistElement(el)
        setSelectedIds(new Set([el.id]))
        setSelectedMindmapNode({ elementId: el.id, nodeId: root.id })
        setActiveTool("select")
      }
    },
    [
      activeTool,
      spacePressed,
      snapToGrid,
      defaults,
      presentationFrames.length,
      createNoteCardAt,
      makeShell,
      persistElement,
      findSnapPort,
    ],
  )

  const handleStagePointerMove = React.useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (activeTool === "eraser") {
        setEraserCursor({ sx: e.clientX, sy: e.clientY, radiusPx: 16 })
      } else if (eraserCursor) {
        setEraserCursor(null)
      }

      // 2-finger touch pan & pinch-to-zoom
      if (e.pointerType === "touch" && touchPointersRef.current.has(e.pointerId)) {
        touchPointersRef.current.set(e.pointerId, { x: e.clientX, y: e.clientY })
        if (touchPointersRef.current.size === 2 && pinchStateRef.current) {
          const pts = Array.from(touchPointersRef.current.values())
          const dist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y)
          const mid: [number, number] = [(pts[0].x + pts[1].x) * 0.5, (pts[0].y + pts[1].y) * 0.5]
          const rect = stageRef.current?.getBoundingClientRect()
          const { startDist, startMid, startViewport } = pinchStateRef.current
          const nextZoom = clamp(startViewport.zoom * (dist / startDist), MIN_ZOOM, MAX_ZOOM)
          const startMidLocalX = startMid[0] - (rect?.left ?? 0)
          const startMidLocalY = startMid[1] - (rect?.top ?? 0)
          const curMidLocalX = mid[0] - (rect?.left ?? 0)
          const curMidLocalY = mid[1] - (rect?.top ?? 0)
          const worldAnchorX = startMidLocalX / startViewport.zoom + startViewport.x
          const worldAnchorY = startMidLocalY / startViewport.zoom + startViewport.y
          applyViewport({
            x: worldAnchorX - curMidLocalX / nextZoom,
            y: worldAnchorY - curMidLocalY / nextZoom,
            zoom: nextZoom,
          })
          return
        }
      }

      const session = dragRef.current
      if (!session) return

      if (session.kind === "pan") {
        const dx = (e.clientX - session.startClientX) / session.startViewport.zoom
        const dy = (e.clientY - session.startClientY) / session.startViewport.zoom
        applyViewport({
          x: session.startViewport.x - dx,
          y: session.startViewport.y - dy,
          zoom: session.startViewport.zoom,
        })
        return
      }

      const worldPt = getStageWorldPoint(e.clientX, e.clientY)

      if (session.kind === "move") {
        const clientDist = Math.hypot(
          e.clientX - session.startClientX,
          e.clientY - session.startClientY,
        )
        if (!session.hasMoved) {
          if (clientDist < 3) return
          session.hasMoved = true
          if (!session.captured) {
            session.captured = true
            try {
              stageRef.current?.setPointerCapture(session.pointerId)
            } catch {
              // Ignore if pointer already released
            }
          }
        }
        let dx = worldPt[0] - session.startWorld[0]
        let dy = worldPt[1] - session.startWorld[1]

        // Compute moving combined box for Smart Guides & Grid Snap
        const movingRects = session.movedIds
          .map((id) => session.initialMap[id])
          .filter(Boolean)
        if (movingRects.length > 0) {
          let minX = Infinity
          let minY = Infinity
          let maxX = -Infinity
          let maxY = -Infinity
          for (const r of movingRects) {
            minX = Math.min(minX, r.x)
            minY = Math.min(minY, r.y)
            maxX = Math.max(maxX, r.x + r.w)
            maxY = Math.max(maxY, r.y + r.h)
          }
          const proposed: XYWH = {
            x: minX + dx,
            y: minY + dy,
            w: maxX - minX,
            h: maxY - minY,
          }

          if (snapToGrid) {
            dx += snapValue(proposed.x, GRID_SIZE) - proposed.x
            dy += snapValue(proposed.y, GRID_SIZE) - proposed.y
            setSmartGuides([])
          } else {
            const movedSet = new Set(session.movedIds)
            const otherRects = Object.values(elementsMapRef.current)
              .filter(
                (el) =>
                  !movedSet.has(el.id) &&
                  el.kind.type !== "connector" &&
                  el.kind.type !== "group",
              )
              .map((el) => elementBounds(el))
            const snapRes = computeSmartGuides(
              proposed,
              otherRects,
              6 / viewportRef.current.zoom,
            )
            dx += snapRes.dx
            dy += snapRes.dy
            setSmartGuides(snapRes.guides)
          }
        }

        setElementsMap((prev) => {
          const next = { ...prev }
          for (const id of session.movedIds) {
            const cur = next[id]
            const init = session.initialMap[id]
            if (!cur || !init) continue
            const nextXywh = { ...init, x: init.x + dx, y: init.y + dy }
            if (
              (cur.kind.type === "brush" || cur.kind.type === "highlighter") &&
              session.initialPointsMap[id]
            ) {
              next[id] = {
                ...cur,
                xywh: nextXywh,
                kind: {
                  ...cur.kind,
                  points: session.initialPointsMap[id].map(
                    ([px, py, pr]) => [px + dx, py + dy, pr] as [number, number, number],
                  ),
                },
              }
            } else if (cur.kind.type === "connector" && session.initialConnectorMap[id]) {
              const initConn = session.initialConnectorMap[id]
              const nextSrc: ConnectorEndpoint =
                initConn.source.kind === "point"
                  ? { kind: "point", x: initConn.source.x + dx, y: initConn.source.y + dy }
                  : initConn.source
              const nextTgt: ConnectorEndpoint =
                initConn.target.kind === "point"
                  ? { kind: "point", x: initConn.target.x + dx, y: initConn.target.y + dy }
                  : initConn.target
              next[id] = {
                ...cur,
                xywh: nextXywh,
                kind: { ...cur.kind, source: nextSrc, target: nextTgt, waypoints: [] },
              }
            } else {
              next[id] = { ...cur, xywh: nextXywh }
            }
          }
          return next
        })
        return
      }

      if (session.kind === "marquee") {
        const rect = normalizeXYWH({
          x: session.startWorld[0],
          y: session.startWorld[1],
          w: worldPt[0] - session.startWorld[0],
          h: worldPt[1] - session.startWorld[1],
        })
        setMarquee(rect)
        const hit = new Set<ElementId>()
        for (const el of Object.values(elementsMapRef.current)) {
          if (el.kind.type === "frame" || el.kind.type === "group") continue
          if (rectsIntersect(rect, elementBounds(el))) {
            hit.add(el.groupId && elementsMapRef.current[el.groupId] ? el.groupId : el.id)
          }
        }
        setSelectedIds(hit)
        return
      }

      if (session.kind === "resize") {
        const dx = worldPt[0] - session.startWorld[0]
        const dy = worldPt[1] - session.startWorld[1]
        const ib = session.initialBounds
        let nx = ib.x
        let ny = ib.y
        let nw = ib.w
        let nh = ib.h

        if (session.handle.includes("e")) nw = Math.max(28, ib.w + dx)
        if (session.handle.includes("s")) nh = Math.max(28, ib.h + dy)
        if (session.handle.includes("w")) {
          nw = Math.max(28, ib.w - dx)
          nx = ib.x + (ib.w - nw)
        }
        if (session.handle.includes("n")) {
          nh = Math.max(28, ib.h - dy)
          ny = ib.y + (ib.h - nh)
        }

        if (snapToGrid) {
          nx = snapValue(nx)
          ny = snapValue(ny)
          nw = Math.max(28, snapValue(nw))
          nh = Math.max(28, snapValue(nh))
        }

        const scaleX = nw / Math.max(1, ib.w)
        const scaleY = nh / Math.max(1, ib.h)

        setElementsMap((prev) => {
          const next = { ...prev }
          for (const id of session.ids) {
            const cur = next[id]
            const init = session.initialMap[id]
            if (!cur || !init) continue
            next[id] = {
              ...cur,
              xywh: {
                x: nx + (init.x - ib.x) * scaleX,
                y: ny + (init.y - ib.y) * scaleY,
                w: Math.max(24, init.w * scaleX),
                h: Math.max(24, init.h * scaleY),
              },
            }
          }
          return next
        })
        return
      }

      if (session.kind === "rotate") {
        const angle = Math.atan2(worldPt[1] - session.center[1], worldPt[0] - session.center[0])
        let deg = session.initialRotate + ((angle - session.startAngle) * 180) / Math.PI
        if (e.shiftKey) deg = Math.round(deg / 15) * 15
        setElementsMap((prev) => {
          const cur = prev[session.elementId]
          if (!cur) return prev
          return { ...prev, [session.elementId]: { ...cur, rotate: deg } }
        })
        return
      }

      if (session.kind === "drawShape" || session.kind === "drawFrame") {
        const wx = snapToGrid ? snapValue(worldPt[0]) : worldPt[0]
        const wy = snapToGrid ? snapValue(worldPt[1]) : worldPt[1]
        const box = normalizeXYWH({
          x: session.startWorld[0],
          y: session.startWorld[1],
          w: wx - session.startWorld[0],
          h: wy - session.startWorld[1],
        })
        setElementsMap((prev) => {
          const cur = prev[session.elementId]
          if (!cur) return prev
          return { ...prev, [session.elementId]: { ...cur, xywh: box } }
        })
        return
      }

      if (session.kind === "connector") {
        const snap = findSnapPort(worldPt, session.sourceElementId)
        setDraftConnector({
          sourceElementId: session.sourceElementId,
          sourceAnchor: session.sourceAnchor,
          sourcePoint: session.sourcePoint,
          currentPoint: worldPt,
          hoverTargetId: snap?.elementId ?? null,
          hoverTargetAnchor: snap?.anchor ?? null,
        })
        return
      }

      if (session.kind === "brush") {
        const pressure = e.pressure > 0 ? e.pressure : 0.5
        setDraftBrush((prev) => {
          if (!prev) return prev
          const last = prev.points[prev.points.length - 1]
          if (last && Math.hypot(worldPt[0] - last[0], worldPt[1] - last[1]) < 1.8) return prev
          return { ...prev, points: [...prev.points, [worldPt[0], worldPt[1], pressure]] }
        })
        return
      }

      if (session.kind === "eraser") {
        const radius = 16 / viewportRef.current.zoom
        const newlyHit: ElementId[] = []
        for (const el of Object.values(elementsMapRef.current)) {
          if (strokeIntersectsCircle(el, worldPt[0], worldPt[1], radius)) {
            session.erasedIds.add(el.id)
            newlyHit.push(el.id)
          }
        }
        if (newlyHit.length > 0) {
          setElementsMap((prev) => {
            const next = { ...prev }
            for (const id of newlyHit) delete next[id]
            return next
          })
        }
        return
      }

      if (session.kind === "reparentMindmap") {
        if (!session.activated && Math.hypot(e.clientX - session.startClientX, e.clientY - session.startClientY) > 6) {
          session.activated = true
          if (!session.captured) {
            session.captured = true
            try {
              stageRef.current?.setPointerCapture(session.pointerId)
            } catch {
              // Ignore if pointer already released
            }
          }
          setReparentDrag({
            elementId: session.elementId,
            sourceNodeId: session.sourceNodeId,
            hoverTargetNodeId: null,
          })
        }
        if (session.activated) {
          // Hit-test mindmap nodes directly from layout so pointer capture never blocks drop detection
          const mm = elementsMapRef.current[session.elementId]
          if (mm && mm.kind.type === "mindmap") {
            const laid = layoutMindmap(
              mm.kind.root,
              [mm.xywh.x, mm.xywh.y],
              mm.kind.layout,
              mm.kind.style,
            )
            let hitId: string | null = null
            for (const node of laid.nodes) {
              if (node.id === session.sourceNodeId) continue
              const r = node.xywh
              if (
                worldPt[0] >= r.x - 8 &&
                worldPt[0] <= r.x + r.w + 8 &&
                worldPt[1] >= r.y - 8 &&
                worldPt[1] <= r.y + r.h + 8
              ) {
                hitId = node.id
                break
              }
            }
            setReparentDrag((prev) =>
              prev && prev.hoverTargetNodeId !== hitId
                ? { ...prev, hoverTargetNodeId: hitId }
                : prev,
            )
          }
        }
      }
    },
    [activeTool, eraserCursor, snapToGrid, applyViewport, findSnapPort],
  )

  const handleStagePointerUp = React.useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (e.pointerType === "touch") {
        touchPointersRef.current.delete(e.pointerId)
        if (touchPointersRef.current.size < 2) {
          pinchStateRef.current = null
        }
      }

      const session = dragRef.current
      dragRef.current = null
      setSmartGuides([])
      setMarquee(null)

      if (!session) return

      if (session.kind === "move" && session.hasMoved) {
        const toCommit = session.movedIds
          .map((id) => elementsMapRef.current[id])
          .filter((el): el is EdgelessElement => Boolean(el))
        persistElementsBatch(toCommit)
        return
      }

      if (session.kind === "resize") {
        const toCommit = session.ids
          .map((id) => elementsMapRef.current[id])
          .filter((el): el is EdgelessElement => Boolean(el))
        persistElementsBatch(toCommit)
        return
      }

      if (session.kind === "rotate") {
        const el = elementsMapRef.current[session.elementId]
        if (el) persistElement(el)
        return
      }

      if (session.kind === "drawShape") {
        const cur = elementsMapRef.current[session.elementId]
        if (!cur) return
        const finalBox: XYWH =
          cur.xywh.w < 14 && cur.xywh.h < 14
            ? { x: session.startWorld[0] - 90, y: session.startWorld[1] - 48, w: 180, h: 96 }
            : { ...cur.xywh, w: Math.max(40, cur.xywh.w), h: Math.max(36, cur.xywh.h) }
        const finalEl = { ...cur, xywh: finalBox }
        persistElement(finalEl)
        setSelectedIds(new Set([finalEl.id]))
        setActiveTool("select")
        return
      }

      if (session.kind === "drawFrame") {
        const cur = elementsMapRef.current[session.elementId]
        if (!cur) return
        const presetInfo =
          FRAME_PRESETS.find((p) => p.id === defaults.framePreset) ?? FRAME_PRESETS[0]
        const finalBox: XYWH =
          cur.xywh.w < 24 && cur.xywh.h < 24
            ? {
                x: session.startWorld[0] - presetInfo.w * 0.5,
                y: session.startWorld[1] - presetInfo.h * 0.5,
                w: presetInfo.w,
                h: presetInfo.h,
              }
            : { ...cur.xywh, w: Math.max(160, cur.xywh.w), h: Math.max(120, cur.xywh.h) }
        const finalEl = { ...cur, xywh: finalBox }
        persistElement(finalEl)
        setSelectedIds(new Set([finalEl.id]))
        setActiveTool("select")
        return
      }

      if (session.kind === "connector") {
        const draft = draftConnectorRef.current
        setDraftConnector(null)
        if (!draft) return
        const dist = Math.hypot(
          draft.currentPoint[0] - draft.sourcePoint[0],
          draft.currentPoint[1] - draft.sourcePoint[1],
        )
        if (dist < 8 && !draft.hoverTargetId) return

        const source: ConnectorEndpoint = draft.sourceElementId
          ? {
              kind: "element",
              elementId: draft.sourceElementId,
              anchor: draft.sourceAnchor,
            }
          : { kind: "point", x: draft.sourcePoint[0], y: draft.sourcePoint[1] }

        const target: ConnectorEndpoint =
          draft.hoverTargetId && draft.hoverTargetAnchor
            ? {
                kind: "element",
                elementId: draft.hoverTargetId,
                anchor: draft.hoverTargetAnchor,
              }
            : { kind: "point", x: draft.currentPoint[0], y: draft.currentPoint[1] }

        const routed = routeConnectorEndpoints(
          defaults.connectorMode,
          source,
          target,
          elementsMapRef.current,
        )
        const connEl = makeShell(waypointsBounds(routed.waypoints), {
          type: "connector",
          mode: defaults.connectorMode,
          source,
          target,
          frontStyle: defaults.connectorFront,
          rearStyle: defaults.connectorRear,
          stroke: defaults.connectorStroke,
          strokeWidth: defaults.connectorStrokeWidth,
          dashed: defaults.connectorDashed,
          label: null,
          waypoints: [], // Leave empty so Rust auto_route_connector_if_needed routes canonically
        })
        persistElement(connEl)
        setSelectedIds(new Set([connEl.id]))
        setActiveTool("select")
        return
      }

      if (session.kind === "brush") {
        const draft = draftBrushRef.current
        setDraftBrush(null)
        if (!draft || draft.points.length === 0) return
        const pts =
          draft.points.length === 1
            ? [
                draft.points[0],
                [draft.points[0][0] + 0.5, draft.points[0][1] + 0.5, draft.points[0][2]] as [
                  number,
                  number,
                  number,
                ],
              ]
            : draft.points
        const pad = Math.max(6, draft.strokeWidth)
        let minX = Infinity
        let minY = Infinity
        let maxX = -Infinity
        let maxY = -Infinity
        for (const p of pts) {
          if (p[0] < minX) minX = p[0]
          if (p[1] < minY) minY = p[1]
          if (p[0] > maxX) maxX = p[0]
          if (p[1] > maxY) maxY = p[1]
        }
        const xywh: XYWH = {
          x: minX - pad,
          y: minY - pad,
          w: Math.max(12, maxX - minX + pad * 2),
          h: Math.max(12, maxY - minY + pad * 2),
        }
        const strokeEl = makeShell(
          xywh,
          draft.kind === "highlighter"
            ? {
                type: "highlighter",
                points: pts,
                color: draft.color,
                strokeWidth: draft.strokeWidth,
              }
            : {
                type: "brush",
                points: pts,
                color: draft.color,
                strokeWidth: draft.strokeWidth,
                penKind: draft.penKind,
              },
        )
        persistElement(strokeEl)
        return
      }

      if (session.kind === "eraser") {
        if (session.erasedIds.size > 0) {
          const ids = Array.from(session.erasedIds)
          void runCommit(async () => {
            await rpcExpect(
              { op: "deleteElements", params: { workspaceId, docId: doc.id, elementIds: ids } },
              "count",
            )
          })
        }
        return
      }

      if (session.kind === "reparentMindmap") {
        const activeReparent = reparentDragRef.current
        setReparentDrag(null)
        if (activeReparent?.hoverTargetNodeId) {
          mutateMindmapTree(activeReparent.elementId, (root) => {
            const res = reparentMindmapNode(
              root,
              activeReparent.sourceNodeId,
              activeReparent.hoverTargetNodeId!,
            )
            return { root: res.root }
          })
        }
      }
    },
    [
      defaults,
      workspaceId,
      doc.id,
      makeShell,
      persistElement,
      persistElementsBatch,
      runCommit,
      mutateMindmapTree,
    ],
  )

  // Commit inline edits (sticky notes, shapes, text, frames, connectors)
  const handleCommitInlineText = React.useCallback(
    (elementId: ElementId, nextText: string) => {
      setEditingElementId(null)
      handleMutateElement(elementId, (el) => {
        if (el.kind.type === "stickyNote") return { ...el, kind: { ...el.kind, text: nextText } }
        if (el.kind.type === "shape") return { ...el, kind: { ...el.kind, text: nextText } }
        if (el.kind.type === "frame") return { ...el, kind: { ...el.kind, title: nextText } }
        if (el.kind.type === "connector") {
          return { ...el, kind: { ...el.kind, label: nextText.length > 0 ? nextText : null } }
        }
        if (el.kind.type === "edgelessText") {
          return {
            ...el,
            kind: { ...el.kind, spans: [{ text: nextText, marks: {} }] },
          }
        }
        return el
      })
    },
    [handleMutateElement],
  )

  const canvasCursor = React.useMemo(() => {
    if (spacePressed || activeTool === "hand") return "grab"
    if (activeTool === "eraser") return "none"
    if (activeTool === "select") return "default"
    if (activeTool === "text") return "text"
    return "crosshair"
  }, [activeTool, spacePressed])

  const singleSelected = selectedElements.length === 1 ? selectedElements[0] : null
  const isSelectionLocked =
    selectedElements.length > 0 && selectedElements.every((e) => e.locked)

  const renderWorldElements = (readOnly: boolean) => (
    <WorldElements
      workspaceId={workspaceId}
      doc={doc}
      elements={elementsList}
      elementsById={elementsMap}
      databases={databases}
      allDocs={allDocs}
      darkMode={darkMode}
      activeTool={activeTool}
      selectedIds={readOnly ? new Set() : selectedIds}
      hoveredId={readOnly ? null : hoveredId}
      editingElementId={readOnly ? null : editingElementId}
      selectedMindmapNode={readOnly ? null : selectedMindmapNode}
      editingMindmapNode={readOnly ? null : editingMindmapNode}
      reparentDrag={readOnly ? null : reparentDrag}
      draftConnector={readOnly ? null : draftConnector}
      draftBrush={readOnly ? null : draftBrush}
      readOnly={readOnly}
      onHoverElement={setHoveredId}
      onElementPointerDown={handleElementPointerDown}
      onElementDoubleClick={handleElementDoubleClick}
      onStartConnectorFromPort={handleStartConnectorFromPort}
      onCommitInlineText={handleCommitInlineText}
      onCancelInlineEdit={() => {
        setEditingElementId(null)
        setEditingMindmapNode(null)
      }}
      onToggleNoteCollapse={(id) =>
        handleMutateElement(id, (el) =>
          el.kind.type === "noteCard"
            ? { ...el, kind: { ...el.kind, collapsed: !el.kind.collapsed } }
            : el,
        )
      }
      onToggleNoteShowInPage={(id) =>
        handleMutateElement(id, (el) =>
          el.kind.type === "noteCard"
            ? { ...el, kind: { ...el.kind, showInPage: !el.kind.showInPage } }
            : el,
        )
      }
      onInsertFramePortal={handleInsertFramePortal}
      onExportFrameSvg={(fid) => void handleExportSvg(fid)}
      onSelectMindmapNode={(eid, nid) => {
        setSelectedIds(new Set([eid]))
        setSelectedMindmapNode({ elementId: eid, nodeId: nid })
      }}
      onStartEditMindmapNode={(eid, nid) => {
        setSelectedIds(new Set([eid]))
        setSelectedMindmapNode({ elementId: eid, nodeId: nid })
        setEditingMindmapNode({ elementId: eid, nodeId: nid })
      }}
      onCommitMindmapNodeText={(eid, nid, text) => {
        setEditingMindmapNode(null)
        mutateMindmapTree(eid, (root) => ({
          root: updateMindmapNodeText(root, nid, text),
        }))
      }}
      onToggleMindmapCollapse={(eid, nid) =>
        mutateMindmapTree(eid, (root) => ({
          root: toggleMindmapCollapse(root, nid),
        }))
      }
      onStartMindmapNodeDrag={handleStartMindmapNodeDrag}
      onHoverMindmapDropTarget={(nid) =>
        setReparentDrag((prev) => (prev ? { ...prev, hoverTargetNodeId: nid } : null))
      }
      onOpenDoc={onOpenDoc}
      renderNoteEditor={renderNoteEditor}
      renderDatabase={renderDatabase}
    />
  )

  return (
    <TooltipProvider delayDuration={220}>
      <div
        ref={stageRef}
        data-testid="edgeless-canvas"
        tabIndex={0}
        onWheel={handleWheel}
        onPointerDown={handleStagePointerDown}
        onPointerMove={handleStagePointerMove}
        onPointerUp={handleStagePointerUp}
        onPointerCancel={handleStagePointerUp}
        onPointerLeave={() => {
          setEraserCursor(null)
          setHoveredId(null)
        }}
        className="relative size-full touch-none overflow-hidden select-none focus:outline-none"
        style={{ cursor: canvasCursor }}
      >
        {/* Infinite 2D Looseleaf Surface Background */}
        <BackgroundLayer
          background={localBackground}
          viewport={viewport}
          darkMode={darkMode}
        />

        {/* World-Space Transformed Canvas Layer */}
        <div
          className={
            cameraAnimating
              ? "pointer-events-none absolute top-0 left-0 origin-top-left transition-transform duration-350 ease-out"
              : "pointer-events-none absolute top-0 left-0 origin-top-left"
          }
          style={{
            transform: `scale(${viewport.zoom}) translate3d(${-viewport.x}px, ${-viewport.y}px, 0)`,
          }}
        >
          {renderWorldElements(false)}
        </div>

        {/* Selection Bounding Box, Resize/Rotate Handles, Marquee, Smart Guides & Eraser Ring */}
        <SelectionOverlay
          viewport={viewport}
          selectionBounds={
            singleSelected?.kind.type === "connector" ? null : selectionBounds
          }
          singleRotation={singleSelected ? singleSelected.rotate : 0}
          isLocked={isSelectionLocked}
          isMultiSelect={selectedElements.length > 1}
          marquee={marquee}
          smartGuides={smartGuides}
          eraserCursor={eraserCursor}
          onStartHandleDrag={handleStartHandleDrag}
        />

        {/* Contextual Floating Selection Toolbar */}
        {selectionBounds && !editingElementId && !editingMindmapNode && (
          <SelectionToolbar
            selectedElements={selectedElements}
            selectionBounds={selectionBounds}
            viewport={viewport}
            stageSize={stageSize}
            onMutateElement={handleMutateElement}
            onGroup={handleGroup}
            onUngroup={handleUngroup}
            onAlign={handleAlign}
            onReorder={handleReorder}
            onToggleLock={handleToggleLock}
            onDuplicate={handleDuplicate}
            onDelete={() => deleteElementsByIds(Array.from(selectedIds))}
            onMindmapAddChild={handleMindmapAddChild}
            onMindmapAddSibling={handleMindmapAddSibling}
            onMindmapAutoLayout={handleMindmapAutoLayout}
            onOpenMindmapImport={() => setMindmapImportOpen(true)}
            onRouteConnector={handleRouteConnector}
            onStartEditLabel={(id) => setEditingElementId(id)}
            onInsertFramePortal={handleInsertFramePortal}
            onExportFrameSvg={(fid) => void handleExportSvg(fid)}
          />
        )}

        {/* Bottom-Center Floating Looseleaf Tool Dock */}
        <EdgelessToolbar
          activeTool={activeTool}
          defaults={defaults}
          canUndo={canUndo}
          canRedo={canRedo}
          databases={databases}
          allDocs={allDocs}
          onSelectTool={setActiveTool}
          onUpdateDefaults={(patch) => setDefaults((prev) => ({ ...prev, ...patch }))}
          onUndo={() => void onUndo()}
          onRedo={() => void onRedo()}
          onStartPresentation={() => setPresentationOpen(true)}
          onExportSvg={() => void handleExportSvg()}
          onExportPng={() => void handleExportPng()}
          onOpenMindmapImport={() => setMindmapImportOpen(true)}
          onUploadImage={handleUploadImage}
          onEmbedDatabase={handleEmbedDatabase}
          onEmbedLinkedDoc={handleEmbedLinkedDoc}
          onCreateAndEmbedDoc={handleCreateAndEmbedDoc}
        />

        {/* Bottom-Left Zoom Controls + Bottom-Right Interactive Minimap */}
        <ZoomMinimapControls
          viewport={viewport}
          stageSize={stageSize}
          elements={elementsList}
          selectedIds={selectedIds}
          background={localBackground}
          snapToGrid={snapToGrid}
          showMinimap={showMinimap}
          onZoomIn={() => zoomAtCenter(1.2)}
          onZoomOut={() => zoomAtCenter(1 / 1.2)}
          onZoomReset={() =>
            applyViewport(
              zoomAroundScreenPoint(viewportRef.current, 1, stageSize.w * 0.5, stageSize.h * 0.5),
              true,
            )
          }
          onFitScreen={handleFitScreen}
          onFitSelection={handleFitSelection}
          onChangeBackground={handleChangeBackground}
          onToggleSnapToGrid={() => setSnapToGrid((v) => !v)}
          onToggleMinimap={() => setShowMinimap((v) => !v)}
          onPanToWorldCenter={(wx, wy) => {
            const z = viewportRef.current.zoom
            applyViewport({
              x: wx - stageSize.w / (2 * z),
              y: wy - stageSize.h / (2 * z),
              zoom: z,
            })
          }}
          onSwitchToPageMode={onSwitchToPageMode}
        />

        {/* Mindmap Outline / XMind Import Modal */}
        <MindmapImportDialog
          open={mindmapImportOpen}
          onOpenChange={setMindmapImportOpen}
          hasSelectedMindmap={singleSelected?.kind.type === "mindmap"}
          defaultLayout={defaults.mindmapLayout}
          defaultStyle={defaults.mindmapStyle}
          onImport={handleImportMindmap}
        />

        {/* Full-Screen Presentation / Slide Mode with Laser Ink Pointer */}
        {presentationOpen && (
          <PresentationOverlay
            frames={presentationFrames}
            background={localBackground}
            darkMode={darkMode}
            renderWorldContent={() => renderWorldElements(true)}
            onExit={() => setPresentationOpen(false)}
            onCreateFirstFrame={() => {
              const center = screenToWorld(stageSize.w * 0.5, stageSize.h * 0.5, viewportRef.current)
              const el = makeShell(
                { x: center[0] - 480, y: center[1] - 270, w: 960, h: 540 },
                {
                  type: "frame",
                  title: "Slide 1",
                  background: "#f8f5ee",
                  preset: "presentation16x9",
                  order: 0,
                },
                1,
              )
              persistElement(el)
              setSelectedIds(new Set([el.id]))
            }}
          />
        )}
      </div>
    </TooltipProvider>
  )
}
