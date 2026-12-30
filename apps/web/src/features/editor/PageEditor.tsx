import * as React from "react"
import { rpcExpect } from "@/api/client"
import type {
  Block,
  BlockId,
  BlockKind,
  DatabaseModel,
  DbCellValue,
  Doc,
  DocMeta,
  FontFamily,
  PaperStock,
  RichTextSpan,
  TextMarks,
} from "@/api/types"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { BacklinksSection } from "./BacklinksSection"
import { BlockItem } from "./BlockItem"
import { DocHeader } from "./DocHeader"
import { FindReplaceBar } from "./FindReplaceBar"
import { FormatToolbar, MobileFormatToolbar } from "./FormatToolbar"
import { MentionMenu, type MentionSelection } from "./MentionMenu"
import {
  applyMarkToRange,
  collectVisibleBlockIds,
  concatSpans,
  findMatchesInBlocks,
  isoDateOffset,
  plainSpan,
  replaceAllInSpans,
  replaceTextRange,
  spansToPlainText,
  toggleBooleanMarkInRange,
} from "./rich-text"
import type { RichTextInputHandle } from "./RichTextInput"
import { SlashMenu } from "./SlashMenu"
import type {
  MentionTriggerState,
  PageEditorProps,
  SlashCommandItem,
  SlashTriggerState,
  TextSelectionState,
} from "./types"

const EMPTY_FIND_RANGES: { start: number; end: number; isActive: boolean }[] = []
const EMPTY_COMMENTS: Doc["comments"] = []

const FONT_FAMILY_CLASSES: Record<FontFamily, string> = {
  hand: "font-hand",
  script: "font-script",
  type: "font-type",
  mono: "font-mono",
  sans: "font-sans",
  serif: "font-serif",
}

function makeTempId(prefix: string): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `${prefix}-${crypto.randomUUID()}`
  }
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`
}

function cloneSubtreeWithNewIds(
  sourceDoc: Doc,
  blockId: BlockId,
  newParentId: BlockId | null,
  targetBlocks: Record<BlockId, Block>,
): BlockId | null {
  const src = sourceDoc.blocks[blockId]
  if (!src) return null
  const now = new Date().toISOString()
  const newId = makeTempId("blk")
  const clonedChildren: BlockId[] = []
  for (const childId of src.children) {
    const cid = cloneSubtreeWithNewIds(sourceDoc, childId, newId, targetBlocks)
    if (cid) clonedChildren.push(cid)
  }
  targetBlocks[newId] = {
    id: newId,
    parentId: newParentId,
    kind: structuredClone(src.kind),
    content: structuredClone(src.content),
    children: clonedChildren,
    createdAt: now,
    updatedAt: now,
  }
  return newId
}

export function PageEditor(props: PageEditorProps): React.JSX.Element {
  const {
    workspaceId,
    doc: propDoc,
    databases,
    allDocs,
    tags,
    customPropertyDefs,
    paperStock,
    fontFamily,
    fontSize,
    fullWidth,
    displayDocInfo,
    displayBacklinks,
    codeLineNumbers,
    onDocMutated,
    onOpenDoc,
    onCreateLinkedDoc,
    onUndo,
    onRedo,
    canUndo,
    canRedo,
    compactNoteMode = false,
    noteContainerBlockId,
    renderDatabase,
    onScrollToBlockRef,
    onOpenAiCopilot,
  } = props

  // Local optimistic document state synchronized with incoming props
  const [doc, setDoc] = React.useState<Doc>(propDoc)
  const docRef = React.useRef<Doc>(propDoc)
  docRef.current = doc

  React.useEffect(() => {
    setDoc(propDoc)
  }, [propDoc])

  const databasesRef = React.useRef(databases)
  databasesRef.current = databases

  // Imperative rich-text block handles for focus & caret manipulation
  const handlesRef = React.useRef<Map<BlockId, RichTextInputHandle>>(new Map())
  const pendingFocusRef = React.useRef<{
    blockId: BlockId
    pos: "start" | "end" | number
  } | null>(null)

  const registerHandle = React.useCallback(
    (blockId: BlockId, handle: RichTextInputHandle | null) => {
      if (handle) {
        handlesRef.current.set(blockId, handle)
        if (pendingFocusRef.current?.blockId === blockId) {
          const { pos } = pendingFocusRef.current
          pendingFocusRef.current = null
          handle.focus(pos)
        }
      } else {
        handlesRef.current.delete(blockId)
      }
    },
    [],
  )

  const focusBlockDeferred = React.useCallback(
    (blockId: BlockId, pos: "start" | "end" | number = "end") => {
      pendingFocusRef.current = { blockId, pos }
      requestAnimationFrame(() => {
        if (pendingFocusRef.current?.blockId !== blockId) return
        pendingFocusRef.current = null
        handlesRef.current.get(blockId)?.focus(pos)
      })
    },
    [],
  )

  // Debounced per-block content persistence timers & monotonic edit version guards
  const saveTimersRef = React.useRef<Map<BlockId, number>>(new Map())
  const blockEditVersionRef = React.useRef<Map<BlockId, number>>(new Map())
  const metaVersionRef = React.useRef<number>(0)
  React.useEffect(() => {
    blockEditVersionRef.current.clear()
    metaVersionRef.current = 0
    return () => {
      for (const timer of saveTimersRef.current.values()) {
        window.clearTimeout(timer)
      }
      saveTimersRef.current.clear()
    }
  }, [propDoc.id])

  // Active editor overlays & UI state
  const [activeBlockId, setActiveBlockId] = React.useState<BlockId | null>(null)
  const [selection, setSelection] = React.useState<TextSelectionState | null>(null)
  const [toolbarMode, setToolbarMode] = React.useState<"default" | "link" | "comment">("default")
  const [slashTrigger, setSlashTrigger] = React.useState<SlashTriggerState | null>(null)
  const [mentionTrigger, setMentionTrigger] = React.useState<MentionTriggerState | null>(null)

  // Multi-block selection
  const [selectedBlockIds, setSelectedBlockIds] = React.useState<Set<BlockId>>(new Set())
  const lastSelectedAnchorRef = React.useRef<BlockId | null>(null)

  // Drag-and-drop state
  const [draggingBlockId, setDraggingBlockId] = React.useState<BlockId | null>(null)
  const draggingBlockIdRef = React.useRef<BlockId | null>(null)
  draggingBlockIdRef.current = draggingBlockId
  const [dragOver, setDragOver] = React.useState<{
    blockId: BlockId
    pos: "before" | "after"
  } | null>(null)

  // Scroll-to-block highlight flash
  const [flashBlockId, setFlashBlockId] = React.useState<BlockId | null>(null)

  // Find & Replace state
  const [findOpen, setFindOpen] = React.useState(false)
  const [findQuery, setFindQuery] = React.useState("")
  const [replaceText, setReplaceText] = React.useState("")
  const [activeMatchIndex, setActiveMatchIndex] = React.useState(0)

  // Determine root block IDs (full document or scoped note container for Edgeless Note Cards)
  const effectiveRootIds = React.useMemo(() => {
    if (noteContainerBlockId && doc.blocks[noteContainerBlockId]) {
      return doc.blocks[noteContainerBlockId].children
    }
    return doc.rootBlockIds
  }, [doc.blocks, doc.rootBlockIds, noteContainerBlockId])

  const effectiveParentForRoots: BlockId | null =
    noteContainerBlockId && doc.blocks[noteContainerBlockId] ? noteContainerBlockId : null

  // Flat visible block list respecting collapsed headings & lists
  const visibleEntries = React.useMemo(
    () => collectVisibleBlockIds(doc, effectiveRootIds),
    [doc, effectiveRootIds],
  )
  const visibleEntriesRef = React.useRef(visibleEntries)
  visibleEntriesRef.current = visibleEntries

  const visibleBlocks = React.useMemo(
    () =>
      visibleEntries
        .map((e) => doc.blocks[e.id])
        .filter((b): b is Block => Boolean(b)),
    [doc.blocks, visibleEntries],
  )

  // Find & Replace matches
  const findMatches = React.useMemo(
    () => (findOpen && findQuery.trim() ? findMatchesInBlocks(visibleBlocks, findQuery) : []),
    [findOpen, findQuery, visibleBlocks],
  )

  React.useEffect(() => {
    if (activeMatchIndex >= findMatches.length) {
      setActiveMatchIndex(0)
    }
  }, [activeMatchIndex, findMatches.length])

  const findRangesByBlock = React.useMemo(() => {
    const map = new Map<BlockId, { start: number; end: number; isActive: boolean }[]>()
    findMatches.forEach((m, idx) => {
      const arr = map.get(m.blockId) ?? []
      arr.push({ start: m.start, end: m.end, isActive: idx === activeMatchIndex })
      map.set(m.blockId, arr)
    })
    return map
  }, [activeMatchIndex, findMatches])

  // Register `onScrollToBlockRef` for external outline / search / backlink jumps
  React.useEffect(() => {
    if (!onScrollToBlockRef) return
    onScrollToBlockRef.current = (blockId: BlockId) => {
      const el = document.querySelector<HTMLElement>(`[data-testid="block-item-${blockId}"]`)
      if (el) {
        el.scrollIntoView({ behavior: "smooth", block: "center" })
      }
      setFlashBlockId(blockId)
      window.setTimeout(() => {
        setFlashBlockId((cur) => (cur === blockId ? null : cur))
      }, 1800)
    }
    return () => {
      onScrollToBlockRef.current = null
    }
  }, [onScrollToBlockRef])

  // Scroll to active find match
  React.useEffect(() => {
    if (!findOpen || findMatches.length === 0) return
    const match = findMatches[activeMatchIndex]
    if (!match) return
    const el = document.querySelector<HTMLElement>(`[data-testid="block-item-${match.blockId}"]`)
    el?.scrollIntoView({ behavior: "smooth", block: "nearest" })
  }, [activeMatchIndex, findMatches, findOpen])

  // Global keyboard shortcuts inside editor: Cmd/Ctrl+F, Cmd/Ctrl+Z, Cmd/Ctrl+Shift+Z, Escape
  React.useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      const mod = e.metaKey || e.ctrlKey
      if (mod && e.key.toLowerCase() === "f") {
        e.preventDefault()
        setFindOpen(true)
        return
      }
      if (mod && e.key.toLowerCase() === "z") {
        const tag = (document.activeElement as HTMLElement | null)?.tagName
        if (tag === "INPUT" || tag === "TEXTAREA") return
        if (e.shiftKey) {
          if (canRedo) {
            e.preventDefault()
            void onRedo()
          }
        } else if (canUndo) {
          e.preventDefault()
          void onUndo()
        }
        return
      }
      if (mod && e.key.toLowerCase() === "y") {
        const tag = (document.activeElement as HTMLElement | null)?.tagName
        if (tag === "INPUT" || tag === "TEXTAREA") return
        if (canRedo) {
          e.preventDefault()
          void onRedo()
        }
        return
      }
      if (e.key === "Escape") {
        if (selectedBlockIds.size > 0) {
          setSelectedBlockIds(new Set())
        }
        if (selection) {
          setSelection(null)
        }
      }
    }
    window.addEventListener("keydown", handleKeyDown)
    return () => window.removeEventListener("keydown", handleKeyDown)
  }, [canRedo, canUndo, onRedo, onUndo, selectedBlockIds.size, selection])

  // ---------------------------------------------------------------------------
  // Document & Block Mutation Helpers (All Persisted via Rust `la-engine` RPC)
  // ---------------------------------------------------------------------------

  const emitDoc = React.useCallback(
    (nextDoc: Doc, nextDbs?: Record<string, DatabaseModel>) => {
      setDoc(nextDoc)
      docRef.current = nextDoc
      onDocMutated(nextDoc, nextDbs)
    },
    [onDocMutated],
  )

  const handleUpdateMeta = React.useCallback(
    async (patch: Partial<DocMeta>) => {
      const cur = docRef.current
      const myVersion = ++metaVersionRef.current
      const nextMeta: DocMeta = {
        ...cur.meta,
        ...patch,
        updatedAt: new Date().toISOString(),
      }
      const optimistic: Doc = { ...cur, meta: nextMeta }
      setDoc(optimistic)
      docRef.current = optimistic
      try {
        const res = await rpcExpect(
          {
            op: "updateDocMeta",
            params: { workspaceId, docId: cur.id, meta: nextMeta },
          },
          "doc",
        )
        const latest = docRef.current
        if (latest.id !== cur.id) return
        emitDoc({
          ...latest,
          meta: myVersion === metaVersionRef.current ? res.value.meta : latest.meta,
          revision: Math.max(latest.revision, res.value.revision),
        })
      } catch {
        const latest = docRef.current
        if (latest.id === cur.id) emitDoc(latest)
      }
    },
    [emitDoc, workspaceId],
  )

  const persistUpdateBlock = React.useCallback(
    async (
      blockId: BlockId,
      patch: { kind?: BlockKind; content?: RichTextSpan[] },
      expectedVersion?: number,
    ) => {
      const cur = docRef.current
      const version =
        expectedVersion !== undefined
          ? expectedVersion
          : (blockEditVersionRef.current.get(blockId) ?? 0) + 1
      if (expectedVersion === undefined) {
        blockEditVersionRef.current.set(blockId, version)
      }
      try {
        const res = await rpcExpect(
          {
            op: "updateBlock",
            params: {
              workspaceId,
              docId: cur.id,
              blockId,
              kind: patch.kind ?? null,
              content: patch.content ?? null,
            },
          },
          "block",
        )
        const latest = docRef.current
        if (latest.id !== cur.id) return
        const currentVer = blockEditVersionRef.current.get(blockId) ?? 0
        if (currentVer !== version || saveTimersRef.current.has(blockId)) {
          // A newer local edit occurred or a debounced save is pending; skip stale overwrite
          return
        }
        if (!latest.blocks[blockId]) return
        const updatedDoc: Doc = {
          ...latest,
          blocks: {
            ...latest.blocks,
            [blockId]: res.value,
          },
          meta: { ...latest.meta, updatedAt: res.value.updatedAt },
        }
        emitDoc(updatedDoc)
      } catch {
        // Keep optimistic state if backend call fails transiently
      }
    },
    [emitDoc, workspaceId],
  )

  const handleUpdateBlock = React.useCallback(
    (
      blockId: BlockId,
      patch: { kind?: BlockKind; content?: RichTextSpan[] },
      immediate = false,
    ) => {
      const cur = docRef.current
      const existing = cur.blocks[blockId]
      if (!existing) return

      const nextVer = (blockEditVersionRef.current.get(blockId) ?? 0) + 1
      blockEditVersionRef.current.set(blockId, nextVer)

      const now = new Date().toISOString()
      const updatedBlock: Block = {
        ...existing,
        kind: patch.kind ?? existing.kind,
        content: patch.content ?? existing.content,
        updatedAt: now,
      }
      const nextDoc: Doc = {
        ...cur,
        blocks: { ...cur.blocks, [blockId]: updatedBlock },
        meta: { ...cur.meta, updatedAt: now },
      }
      setDoc(nextDoc)
      docRef.current = nextDoc

      const prevTimer = saveTimersRef.current.get(blockId)
      if (prevTimer !== undefined) {
        window.clearTimeout(prevTimer)
        saveTimersRef.current.delete(blockId)
      }

      if (immediate || patch.kind !== undefined) {
        void persistUpdateBlock(
          blockId,
          {
            kind: patch.kind,
            content: patch.content,
          },
          nextVer,
        )
      } else {
        const timer = window.setTimeout(() => {
          saveTimersRef.current.delete(blockId)
          const latestBlock = docRef.current.blocks[blockId]
          const verAtFlush = blockEditVersionRef.current.get(blockId) ?? nextVer
          if (latestBlock) {
            void persistUpdateBlock(blockId, { content: latestBlock.content }, verAtFlush)
          }
        }, 280)
        saveTimersRef.current.set(blockId, timer)
      }
    },
    [persistUpdateBlock],
  )

  const handleTransformBlockKind = React.useCallback(
    (blockId: BlockId, nextKind: BlockKind, nextSpans: RichTextSpan[]) => {
      handleUpdateBlock(blockId, { kind: nextKind, content: nextSpans }, true)
      focusBlockDeferred(blockId, "end")
    },
    [focusBlockDeferred, handleUpdateBlock],
  )

  const insertBlockRpc = React.useCallback(
    async (opts: {
      parentId: BlockId | null
      afterBlockId: BlockId | null
      kind: BlockKind
      content?: RichTextSpan[]
      focusPos?: "start" | "end" | false
    }): Promise<Block | null> => {
      const cur = docRef.current
      try {
        const res = await rpcExpect(
          {
            op: "insertBlock",
            params: {
              workspaceId,
              docId: cur.id,
              parentId: opts.parentId,
              afterBlockId: opts.afterBlockId,
              kind: opts.kind,
              content: opts.content ?? [],
            },
          },
          "block",
        )
        const inserted = res.value
        const latest = docRef.current
        if (latest.id !== cur.id) return inserted
        const nextBlocks = { ...latest.blocks, [inserted.id]: inserted }
        let nextRoots = latest.rootBlockIds

        if (opts.parentId && nextBlocks[opts.parentId]) {
          const parent = nextBlocks[opts.parentId]
          const siblings = [...parent.children]
          if (!siblings.includes(inserted.id)) {
            const idx = opts.afterBlockId ? siblings.indexOf(opts.afterBlockId) : -1
            if (idx >= 0) siblings.splice(idx + 1, 0, inserted.id)
            else siblings.push(inserted.id)
          }
          nextBlocks[opts.parentId] = { ...parent, children: siblings }
        } else {
          const siblings = [...latest.rootBlockIds]
          if (!siblings.includes(inserted.id)) {
            const idx = opts.afterBlockId ? siblings.indexOf(opts.afterBlockId) : -1
            if (idx >= 0) siblings.splice(idx + 1, 0, inserted.id)
            else siblings.push(inserted.id)
          }
          nextRoots = siblings
        }

        const nextDoc: Doc = {
          ...latest,
          rootBlockIds: nextRoots,
          blocks: nextBlocks,
          meta: { ...latest.meta, updatedAt: inserted.updatedAt },
        }
        emitDoc(nextDoc)
        if (opts.focusPos !== false) {
          focusBlockDeferred(inserted.id, opts.focusPos ?? "start")
        }
        return inserted
      } catch {
        return null
      }
    },
    [emitDoc, focusBlockDeferred, workspaceId],
  )

  const handleDeleteBlock = React.useCallback(
    async (blockId: BlockId) => {
      const cur = docRef.current
      const entries = visibleEntriesRef.current
      const idx = entries.findIndex((e) => e.id === blockId)
      const prevId = idx > 0 ? entries[idx - 1].id : null
      try {
        const res = await rpcExpect(
          {
            op: "deleteBlock",
            params: { workspaceId, docId: cur.id, blockId },
          },
          "doc",
        )
        emitDoc(res.value)
        setSelectedBlockIds((prev) => {
          if (!prev.has(blockId)) return prev
          const next = new Set(prev)
          next.delete(blockId)
          return next
        })
        if (prevId) focusBlockDeferred(prevId, "end")
      } catch {
        // ignore
      }
    },
    [emitDoc, focusBlockDeferred, workspaceId],
  )

  const handleSplitBlock = React.useCallback(
    async (blockId: BlockId, before: RichTextSpan[], after: RichTextSpan[]) => {
      const cur = docRef.current
      const block = cur.blocks[blockId]
      if (!block) return

      // Pressing Enter on an empty list item exits the list back to a paragraph
      const isEmptyList =
        (block.kind.type === "bulletedList" ||
          block.kind.type === "numberedList" ||
          block.kind.type === "todoList") &&
        spansToPlainText(before).length === 0 &&
        spansToPlainText(after).length === 0

      if (isEmptyList) {
        if (block.parentId) {
          // Outdent nested empty list item first
          await handleOutdentBlock(blockId)
        } else {
          handleUpdateBlock(blockId, { kind: { type: "paragraph" }, content: [] }, true)
          focusBlockDeferred(blockId, "start")
        }
        return
      }

      // Update current block with `before`
      handleUpdateBlock(blockId, { content: before }, true)

      // Determine new sibling block kind
      const nextKind: BlockKind =
        block.kind.type === "bulletedList"
          ? { type: "bulletedList", collapsed: false }
          : block.kind.type === "numberedList"
            ? { type: "numberedList", collapsed: false }
            : block.kind.type === "todoList"
              ? { type: "todoList", checked: false, collapsed: false }
              : { type: "paragraph" }

      await insertBlockRpc({
        parentId: block.parentId,
        afterBlockId: blockId,
        kind: nextKind,
        content: after,
        focusPos: "start",
      })
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [focusBlockDeferred, handleUpdateBlock, insertBlockRpc],
  )

  const handleIndentBlock = React.useCallback(
    async (blockId: BlockId) => {
      const cur = docRef.current
      const block = cur.blocks[blockId]
      if (!block) return
      const siblings = block.parentId
        ? (cur.blocks[block.parentId]?.children ?? [])
        : cur.rootBlockIds
      const idx = siblings.indexOf(blockId)
      if (idx <= 0) return
      const prevSiblingId = siblings[idx - 1]
      const prevSibling = cur.blocks[prevSiblingId]
      if (!prevSibling) return
      try {
        const res = await rpcExpect(
          {
            op: "moveBlock",
            params: {
              workspaceId,
              docId: cur.id,
              blockId,
              newParentId: prevSiblingId,
              index: prevSibling.children.length,
            },
          },
          "doc",
        )
        emitDoc(res.value)
        focusBlockDeferred(blockId, "start")
      } catch {
        // ignore
      }
    },
    [emitDoc, focusBlockDeferred, workspaceId],
  )

  const handleOutdentBlock = React.useCallback(
    async (blockId: BlockId) => {
      const cur = docRef.current
      const block = cur.blocks[blockId]
      if (!block || !block.parentId) return
      const parent = cur.blocks[block.parentId]
      if (!parent) return
      const grandParentId = parent.parentId
      const parentSiblings = grandParentId
        ? (cur.blocks[grandParentId]?.children ?? [])
        : cur.rootBlockIds
      const parentIdx = parentSiblings.indexOf(parent.id)
      try {
        const res = await rpcExpect(
          {
            op: "moveBlock",
            params: {
              workspaceId,
              docId: cur.id,
              blockId,
              newParentId: grandParentId,
              index: Math.max(0, parentIdx + 1),
            },
          },
          "doc",
        )
        emitDoc(res.value)
        focusBlockDeferred(blockId, "start")
      } catch {
        // ignore
      }
    },
    [emitDoc, focusBlockDeferred, workspaceId],
  )

  const handleBackspaceAtStart = React.useCallback(
    async (blockId: BlockId) => {
      const cur = docRef.current
      const block = cur.blocks[blockId]
      if (!block) return

      // 1. Outdent if nested
      if (block.parentId) {
        await handleOutdentBlock(blockId)
        return
      }

      // 2. If non-paragraph text block, turn into paragraph first
      if (
        block.kind.type === "heading" ||
        block.kind.type === "bulletedList" ||
        block.kind.type === "numberedList" ||
        block.kind.type === "todoList" ||
        block.kind.type === "quote" ||
        block.kind.type === "callout"
      ) {
        handleUpdateBlock(blockId, { kind: { type: "paragraph" } }, true)
        focusBlockDeferred(blockId, "start")
        return
      }

      // 3. Merge into previous text block or delete if empty
      const entries = visibleEntriesRef.current
      const idx = entries.findIndex((e) => e.id === blockId)
      if (idx <= 0) return
      const prevId = entries[idx - 1].id
      const prevBlock = cur.blocks[prevId]
      if (!prevBlock) return

      const prevIsText =
        prevBlock.kind.type === "paragraph" ||
        prevBlock.kind.type === "heading" ||
        prevBlock.kind.type === "bulletedList" ||
        prevBlock.kind.type === "numberedList" ||
        prevBlock.kind.type === "todoList" ||
        prevBlock.kind.type === "quote" ||
        prevBlock.kind.type === "callout"

      if (prevIsText) {
        const joinOffset = spansToPlainText(prevBlock.content).length
        const merged = concatSpans(prevBlock.content, block.content)
        await persistUpdateBlock(prevId, { content: merged })
        await handleDeleteBlock(blockId)
        focusBlockDeferred(prevId, joinOffset)
      } else if (spansToPlainText(block.content).length === 0) {
        await handleDeleteBlock(blockId)
      }
    },
    [
      focusBlockDeferred,
      handleDeleteBlock,
      handleOutdentBlock,
      handleUpdateBlock,
      persistUpdateBlock,
    ],
  )

  const handleDuplicateBlock = React.useCallback(
    async (blockId: BlockId) => {
      const cur = docRef.current
      const src = cur.blocks[blockId]
      if (!src) return
      await insertBlockRpc({
        parentId: src.parentId,
        afterBlockId: blockId,
        kind: structuredClone(src.kind),
        content: structuredClone(src.content),
        focusPos: "end",
      })
    },
    [insertBlockRpc],
  )

  const handleMoveBlockRelative = React.useCallback(
    async (blockId: BlockId, direction: "up" | "down") => {
      const cur = docRef.current
      const block = cur.blocks[blockId]
      if (!block) return
      const siblings = block.parentId
        ? (cur.blocks[block.parentId]?.children ?? [])
        : cur.rootBlockIds
      const idx = siblings.indexOf(blockId)
      if (idx === -1) return
      const targetIdx = direction === "up" ? idx - 1 : idx + 1
      if (targetIdx < 0 || targetIdx >= siblings.length) return
      try {
        const res = await rpcExpect(
          {
            op: "moveBlock",
            params: {
              workspaceId,
              docId: cur.id,
              blockId,
              newParentId: block.parentId,
              index: targetIdx,
            },
          },
          "doc",
        )
        emitDoc(res.value)
      } catch {
        // ignore
      }
    },
    [emitDoc, workspaceId],
  )

  const handleDropOnBlock = React.useCallback(
    async (targetBlockId: BlockId, pos: "before" | "after") => {
      const sourceId = draggingBlockIdRef.current
      setDraggingBlockId(null)
      setDragOver(null)
      if (!sourceId || sourceId === targetBlockId) return

      const cur = docRef.current
      const target = cur.blocks[targetBlockId]
      if (!target) return
      const parentId = target.parentId
      const siblings = parentId
        ? (cur.blocks[parentId]?.children ?? [])
        : cur.rootBlockIds
      const filtered = siblings.filter((id) => id !== sourceId)
      const targetIdx = filtered.indexOf(targetBlockId)
      if (targetIdx === -1) return
      const insertIdx = pos === "before" ? targetIdx : targetIdx + 1

      try {
        const res = await rpcExpect(
          {
            op: "moveBlock",
            params: {
              workspaceId,
              docId: cur.id,
              blockId: sourceId,
              newParentId: parentId,
              index: insertIdx,
            },
          },
          "doc",
        )
        emitDoc(res.value)
      } catch {
        // ignore
      }
    },
    [emitDoc, workspaceId],
  )

  // Convert selected blocks to an inline structured Database via Rust RPCs
  const handleConvertBlocksToDatabase = React.useCallback(
    async (blockIds: BlockId[]) => {
      const cur = docRef.current
      const uniqueIds = Array.from(new Set(blockIds)).filter((id) => Boolean(cur.blocks[id]))
      if (uniqueIds.length === 0) return

      try {
        const created = await rpcExpect(
          {
            op: "createDatabase",
            params: {
              workspaceId,
              docId: cur.id,
              title: `${cur.meta.title || "Page"} Table`,
            },
          },
          "database",
        )
        let dbModel = created.value
        const titleCol = dbModel.columns.find((c) => c.columnType.type === "title")
        const statusCol = dbModel.columns.find((c) => c.columnType.type === "select")

        for (const bid of uniqueIds) {
          const blk = cur.blocks[bid]
          if (!blk) continue
          const text = spansToPlainText(blk.content).trim() || "Untitled Item"
          const cells: Record<string, DbCellValue> = {}
          if (titleCol) cells[titleCol.id] = { type: "text", value: text }
          if (statusCol) {
            const done = blk.kind.type === "todoList" && blk.kind.checked
            cells[statusCol.id] = { type: "select", value: done ? "done" : "todo" }
          }
          const updated = await rpcExpect(
            {
              op: "addDatabaseRow",
              params: { workspaceId, databaseId: dbModel.id, cells },
            },
            "database",
          )
          dbModel = updated.value
        }

        // Replace converted blocks with the new inline database block via `replaceDocBlocks`
        const removeSet = new Set(uniqueIds)
        const nextBlocks: Record<BlockId, Block> = {}
        for (const [id, blk] of Object.entries(cur.blocks)) {
          if (removeSet.has(id)) continue
          nextBlocks[id] = {
            ...blk,
            children: blk.children.filter((cid) => !removeSet.has(cid)),
          }
        }

        const firstRootIdx = cur.rootBlockIds.findIndex((id) => removeSet.has(id))
        const nextRoots = cur.rootBlockIds.filter((id) => !removeSet.has(id))
        const now = new Date().toISOString()
        const dbBlockId = makeTempId("blk-db")
        nextBlocks[dbBlockId] = {
          id: dbBlockId,
          parentId: null,
          kind: { type: "database", databaseId: dbModel.id },
          content: [],
          children: [],
          createdAt: now,
          updatedAt: now,
        }
        const insertAt = firstRootIdx >= 0 ? Math.min(firstRootIdx, nextRoots.length) : nextRoots.length
        nextRoots.splice(insertAt, 0, dbBlockId)

        const replaced = await rpcExpect(
          {
            op: "replaceDocBlocks",
            params: {
              workspaceId,
              docId: cur.id,
              rootBlockIds: nextRoots,
              blocks: nextBlocks,
            },
          },
          "doc",
        )
        setSelectedBlockIds(new Set())
        emitDoc(replaced.value, {
          ...databasesRef.current,
          [dbModel.id]: dbModel,
        })
      } catch {
        // ignore
      }
    },
    [emitDoc, workspaceId],
  )

  // Convert an inline Database back into Page blocks
  const handleConvertDatabaseToBlocks = React.useCallback(
    async (databaseId: string) => {
      const cur = docRef.current
      let db = databasesRef.current[databaseId]
      if (!db) {
        try {
          const res = await rpcExpect(
            { op: "getDatabase", params: { workspaceId, databaseId } },
            "database",
          )
          db = res.value
        } catch {
          return
        }
      }

      const titleCol = db.columns.find((c) => c.columnType.type === "title")
      const statusCol = db.columns.find((c) => c.columnType.type === "select")
      const now = new Date().toISOString()
      const newBlocks: Block[] = db.rows.map((row) => {
        const titleCell = titleCol ? row.cells[titleCol.id] : undefined
        const titleText =
          titleCell?.type === "text"
            ? titleCell.value
            : titleCell?.type === "richText"
              ? spansToPlainText(titleCell.value)
              : "Untitled"
        const statusCell = statusCol ? row.cells[statusCol.id] : undefined
        const isDone = statusCell?.type === "select" && statusCell.value === "done"
        return {
          id: makeTempId("blk-row"),
          parentId: null,
          kind: { type: "todoList", checked: isDone, collapsed: false },
          content: plainSpan(titleText),
          children: [],
          createdAt: now,
          updatedAt: now,
        }
      })

      const dbBlockId = Object.values(cur.blocks).find(
        (b) => b.kind.type === "database" && b.kind.databaseId === databaseId,
      )?.id

      const nextBlocks: Record<BlockId, Block> = {}
      for (const [id, blk] of Object.entries(cur.blocks)) {
        if (id === dbBlockId) continue
        nextBlocks[id] = {
          ...blk,
          children: blk.children.filter((cid) => cid !== dbBlockId),
        }
      }

      const insertAt = dbBlockId
        ? Math.max(0, cur.rootBlockIds.indexOf(dbBlockId))
        : cur.rootBlockIds.length
      const nextRoots = cur.rootBlockIds.filter((id) => id !== dbBlockId)
      const insertedIds: BlockId[] = []
      for (const b of newBlocks) {
        nextBlocks[b.id] = b
        insertedIds.push(b.id)
      }
      nextRoots.splice(Math.min(insertAt, nextRoots.length), 0, ...insertedIds)

      try {
        const replaced = await rpcExpect(
          {
            op: "replaceDocBlocks",
            params: {
              workspaceId,
              docId: cur.id,
              rootBlockIds: nextRoots,
              blocks: nextBlocks,
            },
          },
          "doc",
        )
        await rpcExpect({ op: "deleteDatabase", params: { workspaceId, databaseId } }, "ack").catch(
          () => undefined,
        )
        const nextDbs = { ...databasesRef.current }
        delete nextDbs[databaseId]
        emitDoc(replaced.value, nextDbs)
      } catch {
        // ignore
      }
    },
    [emitDoc, workspaceId],
  )

  // Note Slicer: slice all root blocks AFTER `blockId` into a tactile `NoteContainer` block
  const handleSplitNoteHere = React.useCallback(
    async (blockId: BlockId) => {
      const cur = docRef.current
      const idx = cur.rootBlockIds.indexOf(blockId)
      if (idx === -1) return
      const followingIds = cur.rootBlockIds.slice(idx + 1)
      const now = new Date().toISOString()
      const containerId = makeTempId("blk-note")
      const nextBlocks: Record<BlockId, Block> = { ...cur.blocks }

      for (const fid of followingIds) {
        if (nextBlocks[fid]) {
          nextBlocks[fid] = { ...nextBlocks[fid], parentId: containerId }
        }
      }

      nextBlocks[containerId] = {
        id: containerId,
        parentId: null,
        kind: {
          type: "noteContainer",
          title: "Sliced Note Card",
          paperStock: "card",
          showInPage: true,
        },
        content: [],
        children: followingIds,
        createdAt: now,
        updatedAt: now,
      }

      const nextRoots = [...cur.rootBlockIds.slice(0, idx + 1), containerId]
      try {
        const res = await rpcExpect(
          {
            op: "replaceDocBlocks",
            params: {
              workspaceId,
              docId: cur.id,
              rootBlockIds: nextRoots,
              blocks: nextBlocks,
            },
          },
          "doc",
        )
        emitDoc(res.value)
      } catch {
        // ignore
      }
    },
    [emitDoc, workspaceId],
  )

  const handleApplyTemplate = React.useCallback(
    async (templateDocId: string) => {
      const cur = docRef.current
      try {
        const tplRes = await rpcExpect(
          { op: "getDoc", params: { workspaceId, docId: templateDocId } },
          "doc",
        )
        const tpl = tplRes.value
        const nextBlocks: Record<BlockId, Block> = {}
        const nextRoots: BlockId[] = []
        for (const rid of tpl.rootBlockIds) {
          const cid = cloneSubtreeWithNewIds(tpl, rid, null, nextBlocks)
          if (cid) nextRoots.push(cid)
        }
        const replaced = await rpcExpect(
          {
            op: "replaceDocBlocks",
            params: {
              workspaceId,
              docId: cur.id,
              rootBlockIds: nextRoots,
              blocks: nextBlocks,
            },
          },
          "doc",
        )
        emitDoc(replaced.value)
      } catch {
        // ignore
      }
    },
    [emitDoc, workspaceId],
  )

  // ---------------------------------------------------------------------------
  // Slash Menu Execution
  // ---------------------------------------------------------------------------

  const handleSelectSlashItem = React.useCallback(
    async (item: SlashCommandItem) => {
      const trigger = slashTrigger
      setSlashTrigger(null)
      if (!trigger) return

      const cur = docRef.current
      const block = cur.blocks[trigger.blockId]
      if (!block) return

      // Strip the `/query` trigger text from the block
      const removeEnd = trigger.triggerOffset + 1 + trigger.query.length
      const cleanedSpans = replaceTextRange(
        block.content,
        trigger.triggerOffset,
        removeEnd,
        "",
      )
      const cleanedPlain = spansToPlainText(cleanedSpans).trim()

      // Action-based slash commands
      if (item.action) {
        if (item.action === "open-ai-copilot") {
          handleUpdateBlock(block.id, { content: cleanedSpans }, true)
          onOpenAiCopilot?.()
          return
        }
        if (item.action === "delete-block") {
          await handleDeleteBlock(block.id)
          return
        }
        if (item.action === "duplicate-block") {
          handleUpdateBlock(block.id, { content: cleanedSpans }, true)
          await handleDuplicateBlock(block.id)
          return
        }
        if (item.action === "split-note") {
          handleUpdateBlock(block.id, { content: cleanedSpans }, true)
          await handleSplitNoteHere(block.id)
          return
        }
        if (
          item.action === "insert-date-today" ||
          item.action === "insert-date-tomorrow" ||
          item.action === "insert-date-yesterday"
        ) {
          const offsetDays =
            item.action === "insert-date-today"
              ? 0
              : item.action === "insert-date-tomorrow"
                ? 1
                : -1
          const iso = isoDateOffset(offsetDays)
          const next = replaceTextRange(
            cleanedSpans,
            trigger.triggerOffset,
            trigger.triggerOffset,
            iso,
            { dateRef: iso },
          )
          handleUpdateBlock(block.id, { content: next }, true)
          focusBlockDeferred(block.id, trigger.triggerOffset + iso.length)
          return
        }
        if (item.action === "create-linked-doc") {
          const created = await onCreateLinkedDoc(cleanedPlain || "Untitled Linked Doc")
          const label = `@${created.meta.title}`
          const next = replaceTextRange(
            cleanedSpans,
            trigger.triggerOffset,
            trigger.triggerOffset,
            label,
            { docRef: created.id },
          )
          handleUpdateBlock(block.id, { content: next }, true)
          focusBlockDeferred(block.id, trigger.triggerOffset + label.length)
          return
        }
        if (
          item.action === "insert-database-table" ||
          item.action === "insert-database-kanban" ||
          item.action === "insert-database-calendar"
        ) {
          const dbTitle =
            item.action === "insert-database-kanban"
              ? "Kanban Board"
              : item.action === "insert-database-calendar"
                ? "Calendar Tracker"
                : "Inline Database"
          const created = await rpcExpect(
            {
              op: "createDatabase",
              params: { workspaceId, docId: cur.id, title: dbTitle },
            },
            "database",
          )
          let dbModel = created.value
          if (item.action === "insert-database-kanban") {
            const kanban = dbModel.views.find((v) => v.kind === "kanban")
            if (kanban) {
              const updated = await rpcExpect(
                {
                  op: "updateDatabase",
                  params: {
                    workspaceId,
                    database: { ...dbModel, activeViewId: kanban.id },
                  },
                },
                "database",
              )
              dbModel = updated.value
            }
          } else if (item.action === "insert-database-calendar") {
            const calViewId = makeTempId("view-cal")
            const updated = await rpcExpect(
              {
                op: "upsertDatabaseView",
                params: {
                  workspaceId,
                  databaseId: dbModel.id,
                  view: {
                    id: calViewId,
                    name: "Calendar",
                    kind: "calendar",
                    filters: [],
                    sorts: [],
                    groupBy: null,
                    hiddenColumnIds: [],
                    columnWidths: {},
                    dateColumnId: null,
                    coverColumnId: null,
                  },
                },
              },
              "database",
            )
            const activated = await rpcExpect(
              {
                op: "updateDatabase",
                params: {
                  workspaceId,
                  database: { ...updated.value, activeViewId: calViewId },
                },
              },
              "database",
            )
            dbModel = activated.value
          }

          const nextDbs = { ...databasesRef.current, [dbModel.id]: dbModel }
          databasesRef.current = nextDbs
          onDocMutated(docRef.current, nextDbs)

          const dbKind: BlockKind = { type: "database", databaseId: dbModel.id }
          if (cleanedPlain.length === 0) {
            handleUpdateBlock(block.id, { kind: dbKind, content: [] }, true)
          } else {
            handleUpdateBlock(block.id, { content: cleanedSpans }, true)
            await insertBlockRpc({
              parentId: block.parentId,
              afterBlockId: block.id,
              kind: dbKind,
              content: [],
              focusPos: false,
            })
          }
          return
        }
      }

      // Block-kind slash commands
      if (item.kind) {
        const defaultContent =
          item.kind.type === "code" && item.kind.language === "mermaid"
            ? plainSpan("flowchart LR\n  A[Idea] --> B[Looseleaf Page]\n  B --> C[Edgeless Canvas]")
            : item.kind.type === "code" && item.kind.language === "svg"
              ? plainSpan(
                  '<svg viewBox="0 0 220 90" xmlns="http://www.w3.org/2000/svg">\n  <rect x="8" y="8" width="204" height="74" rx="10" fill="#f7e38a" stroke="#2a2420" stroke-width="2.5"/>\n  <text x="110" y="52" text-anchor="middle" font-size="18" fill="#2a2420">Looseleaf SVG</text>\n</svg>',
                )
              : cleanedSpans

        const isNonTextBlock =
          item.kind.type === "divider" ||
          item.kind.type === "image" ||
          item.kind.type === "attachment" ||
          item.kind.type === "bookmark" ||
          item.kind.type === "simpleTable" ||
          item.kind.type === "latex" ||
          item.kind.type === "embedDoc" ||
          item.kind.type === "surfaceRef" ||
          item.kind.type === "embedWeb" ||
          item.kind.type === "noteContainer" ||
          item.kind.type === "code"

        if (cleanedPlain.length === 0 || !isNonTextBlock) {
          handleUpdateBlock(block.id, { kind: item.kind, content: defaultContent }, true)
          if (!isNonTextBlock) {
            focusBlockDeferred(block.id, "end")
          }
        } else {
          handleUpdateBlock(block.id, { content: cleanedSpans }, true)
          await insertBlockRpc({
            parentId: block.parentId,
            afterBlockId: block.id,
            kind: item.kind,
            content:
              item.kind.type === "code" ? defaultContent : [],
            focusPos: isNonTextBlock ? false : "start",
          })
        }
      }
    },
    [
      focusBlockDeferred,
      handleDeleteBlock,
      handleDuplicateBlock,
      handleSplitNoteHere,
      handleUpdateBlock,
      insertBlockRpc,
      onCreateLinkedDoc,
      onDocMutated,
      onOpenAiCopilot,
      slashTrigger,
      workspaceId,
    ],
  )

  // ---------------------------------------------------------------------------
  // Mention (`@` / `[[`) Execution
  // ---------------------------------------------------------------------------

  const handleSelectMention = React.useCallback(
    async (choice: MentionSelection) => {
      const trigger = mentionTrigger
      setMentionTrigger(null)
      if (!trigger) return

      const cur = docRef.current
      const block = cur.blocks[trigger.blockId]
      if (!block) return

      const triggerLen = trigger.trigger.length + trigger.query.length
      const replaceEnd = trigger.triggerOffset + triggerLen

      let chipText = ""
      let chipMarks: TextMarks = {}

      if (choice.type === "doc") {
        chipText = `@${choice.doc.title || "Untitled"}`
        chipMarks = { docRef: choice.doc.id }
      } else if (choice.type === "create-doc") {
        const created = await onCreateLinkedDoc(choice.title)
        chipText = `@${created.meta.title}`
        chipMarks = { docRef: created.id }
      } else {
        chipText = choice.isoDate
        chipMarks = { dateRef: choice.isoDate }
      }

      const withChip = replaceTextRange(
        block.content,
        trigger.triggerOffset,
        replaceEnd,
        chipText,
        chipMarks,
      )
      // Append trailing space so caret exits the chip cleanly
      const withSpace = replaceTextRange(
        withChip,
        trigger.triggerOffset + chipText.length,
        trigger.triggerOffset + chipText.length,
        " ",
        {},
      )
      handleUpdateBlock(block.id, { content: withSpace }, true)
      focusBlockDeferred(block.id, trigger.triggerOffset + chipText.length + 1)
    },
    [focusBlockDeferred, handleUpdateBlock, mentionTrigger, onCreateLinkedDoc],
  )

  // ---------------------------------------------------------------------------
  // Floating Format Toolbar & Mobile Toolbar Handlers
  // ---------------------------------------------------------------------------

  const handleToggleMarkOnSelection = React.useCallback(
    (mark: "bold" | "italic" | "underline" | "strike" | "code") => {
      if (!selection) return
      const blk = docRef.current.blocks[selection.blockId]
      if (!blk) return
      const next = toggleBooleanMarkInRange(blk.content, selection.start, selection.end, mark)
      handleUpdateBlock(blk.id, { content: next }, true)
      setSelection((prev) =>
        prev
          ? {
              ...prev,
              activeMarks: {
                ...prev.activeMarks,
                [mark]: !prev.activeMarks[mark],
              },
            }
          : null,
      )
    },
    [handleUpdateBlock, selection],
  )

  const handleApplyMarkPatchOnSelection = React.useCallback(
    (patch: Partial<TextMarks>) => {
      if (!selection) return
      const blk = docRef.current.blocks[selection.blockId]
      if (!blk) return
      const next = applyMarkToRange(blk.content, selection.start, selection.end, patch)
      handleUpdateBlock(blk.id, { content: next }, true)
      setSelection((prev) =>
        prev ? { ...prev, activeMarks: { ...prev.activeMarks, ...patch } } : null,
      )
    },
    [handleUpdateBlock, selection],
  )

  const handleAddCommentFromSelection = React.useCallback(
    async (body: string) => {
      if (!selection) return
      const cur = docRef.current
      const blk = cur.blocks[selection.blockId]
      if (!blk) return
      const res = await rpcExpect(
        {
          op: "addComment",
          params: {
            workspaceId,
            docId: cur.id,
            blockId: blk.id,
            anchorQuote: selection.selectedText.slice(0, 120),
            author: "You",
            body,
          },
        },
        "comment",
      )
      const comment = res.value
      const nextSpans = applyMarkToRange(blk.content, selection.start, selection.end, {
        commentId: comment.id,
      })
      const nextDoc: Doc = {
        ...docRef.current,
        comments: [...docRef.current.comments, comment],
      }
      emitDoc(nextDoc)
      handleUpdateBlock(blk.id, { content: nextSpans }, true)
    },
    [emitDoc, handleUpdateBlock, selection, workspaceId],
  )

  const handleReplyComment = React.useCallback(
    async (commentId: string, body: string) => {
      const cur = docRef.current
      const res = await rpcExpect(
        {
          op: "replyComment",
          params: { workspaceId, docId: cur.id, commentId, author: "You", body },
        },
        "comment",
      )
      emitDoc({
        ...docRef.current,
        comments: docRef.current.comments.map((c) => (c.id === commentId ? res.value : c)),
      })
    },
    [emitDoc, workspaceId],
  )

  const handleResolveComment = React.useCallback(
    async (commentId: string, resolved: boolean) => {
      const cur = docRef.current
      const res = await rpcExpect(
        {
          op: "resolveComment",
          params: { workspaceId, docId: cur.id, commentId, resolved },
        },
        "comment",
      )
      emitDoc({
        ...docRef.current,
        comments: docRef.current.comments.map((c) => (c.id === commentId ? res.value : c)),
      })
    },
    [emitDoc, workspaceId],
  )

  const handleDeleteComment = React.useCallback(
    async (commentId: string) => {
      const cur = docRef.current
      await rpcExpect(
        { op: "deleteComment", params: { workspaceId, docId: cur.id, commentId } },
        "ack",
      )
      emitDoc({
        ...docRef.current,
        comments: docRef.current.comments.filter((c) => c.id !== commentId),
      })
    },
    [emitDoc, workspaceId],
  )

  // Mobile toolbar actions apply to active selection or whole active block
  const applyMobileMark = React.useCallback(
    (kind: "bold" | "italic" | "highlight") => {
      const targetId = selection?.blockId ?? activeBlockId ?? visibleEntries[0]?.id
      if (!targetId) return
      const blk = docRef.current.blocks[targetId]
      if (!blk) return
      const len = spansToPlainText(blk.content).length
      const start = selection?.blockId === targetId ? selection.start : 0
      const end = selection?.blockId === targetId ? selection.end : len
      if (start === end) return
      const next =
        kind === "highlight"
          ? applyMarkToRange(blk.content, start, end, { highlight: "yellow" })
          : toggleBooleanMarkInRange(blk.content, start, end, kind)
      handleUpdateBlock(targetId, { content: next }, true)
    },
    [activeBlockId, handleUpdateBlock, selection, visibleEntries],
  )

  // ---------------------------------------------------------------------------
  // Find & Replace Actions
  // ---------------------------------------------------------------------------

  const handleReplaceCurrent = React.useCallback(() => {
    const match = findMatches[activeMatchIndex]
    if (!match) return
    const blk = docRef.current.blocks[match.blockId]
    if (!blk) return
    const next = replaceTextRange(blk.content, match.start, match.end, replaceText)
    handleUpdateBlock(blk.id, { content: next }, true)
  }, [activeMatchIndex, findMatches, handleUpdateBlock, replaceText])

  const handleReplaceAll = React.useCallback(() => {
    if (!findQuery.trim()) return
    const affectedBlocks = new Set(findMatches.map((m) => m.blockId))
    for (const bid of affectedBlocks) {
      const blk = docRef.current.blocks[bid]
      if (!blk) continue
      const res = replaceAllInSpans(blk.content, findQuery, replaceText)
      if (res.count > 0) {
        handleUpdateBlock(bid, { content: res.spans }, true)
      }
    }
  }, [findMatches, findQuery, handleUpdateBlock, replaceText])

  // ---------------------------------------------------------------------------
  // Multi-Block Selection & Batch Operations
  // ---------------------------------------------------------------------------

  const handleToggleSelectBlock = React.useCallback(
    (blockId: BlockId, shiftKey: boolean) => {
      setSelectedBlockIds((prev) => {
        const next = new Set(prev)
        if (shiftKey && lastSelectedAnchorRef.current && lastSelectedAnchorRef.current !== blockId) {
          const ids = visibleEntriesRef.current.map((e) => e.id)
          const a = ids.indexOf(lastSelectedAnchorRef.current)
          const b = ids.indexOf(blockId)
          if (a !== -1 && b !== -1) {
            const [lo, hi] = a < b ? [a, b] : [b, a]
            for (let i = lo; i <= hi; i++) next.add(ids[i])
            return next
          }
        }
        if (next.has(blockId)) next.delete(blockId)
        else next.add(blockId)
        lastSelectedAnchorRef.current = blockId
        return next
      })
    },
    [],
  )

  const handleBatchDelete = async () => {
    const ids = Array.from(selectedBlockIds)
    for (const id of ids) {
      await handleDeleteBlock(id)
    }
    setSelectedBlockIds(new Set())
  }

  const handleBatchDuplicate = async () => {
    const ids = visibleEntries.map((e) => e.id).filter((id) => selectedBlockIds.has(id))
    for (const id of ids) {
      await handleDuplicateBlock(id)
    }
    setSelectedBlockIds(new Set())
  }

  const handleBatchTurnInto = (kind: BlockKind) => {
    for (const id of selectedBlockIds) {
      handleUpdateBlock(id, { kind }, true)
    }
    setSelectedBlockIds(new Set())
  }

  // ---------------------------------------------------------------------------
  // Recursive Block List Renderer (honoring collapsed heading sections)
  // ---------------------------------------------------------------------------

  const commentsByBlock = React.useMemo(() => {
    const map = new Map<BlockId, Doc["comments"]>()
    for (const c of doc.comments) {
      if (!c.blockId) continue
      const arr = map.get(c.blockId) ?? []
      arr.push(c)
      map.set(c.blockId, arr)
    }
    return map
  }, [doc.comments])

  const renderSiblingList = (siblingIds: BlockId[], depth: number): React.ReactNode => {
    const nodes: React.ReactNode[] = []
    let collapsedHeadingLevel: number | null = null
    let numberedRun = 0

    for (const id of siblingIds) {
      const blk = doc.blocks[id]
      if (!blk) continue

      if (blk.kind.type === "heading") {
        if (collapsedHeadingLevel !== null && blk.kind.level > collapsedHeadingLevel) {
          continue
        }
        collapsedHeadingLevel = blk.kind.collapsed ? blk.kind.level : null
      } else if (collapsedHeadingLevel !== null) {
        continue
      }

      if (blk.kind.type === "numberedList") numberedRun += 1
      else numberedRun = 0

      nodes.push(
        <BlockItem
          key={blk.id}
          workspaceId={workspaceId}
          doc={doc}
          block={blk}
          depth={depth}
          numberedIndex={numberedRun}
          databases={databases}
          allDocs={allDocs}
          codeLineNumbers={codeLineNumbers}
          isSelected={selectedBlockIds.has(blk.id)}
          isHighlightedFlash={flashBlockId === blk.id}
          dragOverPosition={dragOver?.blockId === blk.id ? dragOver.pos : null}
          slashOpen={slashTrigger?.blockId === blk.id}
          mentionOpen={mentionTrigger?.blockId === blk.id}
          findRanges={findRangesByBlock.get(blk.id) ?? EMPTY_FIND_RANGES}
          blockComments={commentsByBlock.get(blk.id) ?? EMPTY_COMMENTS}
          renderDatabase={renderDatabase}
          renderChildren={(parent, nextDepth) => renderSiblingList(parent.children, nextDepth)}
          onUpdateBlock={handleUpdateBlock}
          onTransformBlock={handleTransformBlockKind}
          onSplitBlock={(bid, before, after) => void handleSplitBlock(bid, before, after)}
          onBackspaceAtStart={(bid) => void handleBackspaceAtStart(bid)}
          onIndentBlock={(bid) => void handleIndentBlock(bid)}
          onOutdentBlock={(bid) => void handleOutdentBlock(bid)}
          onDuplicateBlock={(bid) => void handleDuplicateBlock(bid)}
          onDeleteBlock={(bid) => void handleDeleteBlock(bid)}
          onMoveBlockRelative={(bid, dir) => void handleMoveBlockRelative(bid, dir)}
          onConvertToDatabase={handleConvertBlocksToDatabase}
          onConvertDatabaseToBlocks={handleConvertDatabaseToBlocks}
          onSplitNoteHere={(bid) => void handleSplitNoteHere(bid)}
          onInsertBlockInsideContainer={(cid) =>
            void insertBlockRpc({
              parentId: cid,
              afterBlockId: null,
              kind: { type: "paragraph" },
              content: [],
              focusPos: "start",
            })
          }
          onToggleSelectBlock={handleToggleSelectBlock}
          onDragStartBlock={setDraggingBlockId}
          onDragOverBlock={(bid, pos) => setDragOver({ blockId: bid, pos })}
          onDropOnBlock={(bid, pos) => void handleDropOnBlock(bid, pos)}
          onDragEndBlock={() => {
            setDraggingBlockId(null)
            setDragOver(null)
          }}
          onFocusPrevBlock={(bid) => {
            const entries = visibleEntriesRef.current
            const idx = entries.findIndex((e) => e.id === bid)
            if (idx > 0) focusBlockDeferred(entries[idx - 1].id, "end")
          }}
          onFocusNextBlock={(bid) => {
            const entries = visibleEntriesRef.current
            const idx = entries.findIndex((e) => e.id === bid)
            if (idx >= 0 && idx < entries.length - 1) {
              focusBlockDeferred(entries[idx + 1].id, "start")
            }
          }}
          onSelectionChange={(sel) => {
            setSelection(sel)
            setToolbarMode("default")
          }}
          onTriggerSlash={setSlashTrigger}
          onTriggerMention={setMentionTrigger}
          onOpenLinkEditor={(sel) => {
            setSelection(sel)
            setToolbarMode("link")
          }}
          onFocusBlock={setActiveBlockId}
          onOpenDoc={onOpenDoc}
          onDatabaseChange={(updatedDb) => {
            const nextDbs = { ...databasesRef.current, [updatedDb.id]: updatedDb }
            databasesRef.current = nextDbs
            onDocMutated(docRef.current, nextDbs)
          }}
          onReplyComment={handleReplyComment}
          onResolveComment={handleResolveComment}
          onDeleteComment={handleDeleteComment}
          registerHandle={registerHandle}
        />,
      )
    }

    return nodes
  }

  // Determine whether document is considered empty (for AFFiNE blank-doc quick-start strip)
  const isEmptyDoc = React.useMemo(() => {
    if (compactNoteMode) return false
    if (effectiveRootIds.length === 0) return true
    if (effectiveRootIds.length === 1) {
      const only = doc.blocks[effectiveRootIds[0]]
      return (
        only?.kind.type === "paragraph" &&
        only.children.length === 0 &&
        spansToPlainText(only.content).trim().length === 0
      )
    }
    return false
  }, [compactNoteMode, doc.blocks, effectiveRootIds])

  const [creatingFirstBlock, setCreatingFirstBlock] = React.useState(false)
  React.useEffect(() => {
    setCreatingFirstBlock(false)
  }, [doc.id])

  const handleFocusOrCreateFirstBlock = React.useCallback(async () => {
    if (effectiveRootIds.length > 0) {
      focusBlockDeferred(effectiveRootIds[0], "end")
      return
    }
    setCreatingFirstBlock(true)
    try {
      await insertBlockRpc({
        parentId: effectiveParentForRoots,
        afterBlockId: null,
        kind: { type: "paragraph" },
        content: [],
        focusPos: "start",
      })
    } finally {
      setCreatingFirstBlock(false)
    }
  }, [effectiveParentForRoots, effectiveRootIds, focusBlockDeferred, insertBlockRpc])

  const handleAppendBlankParagraph = React.useCallback(async () => {
    const lastId = effectiveRootIds[effectiveRootIds.length - 1] ?? null
    const lastBlock = lastId ? docRef.current.blocks[lastId] : undefined
    if (
      lastBlock &&
      lastBlock.kind.type === "paragraph" &&
      spansToPlainText(lastBlock.content).length === 0
    ) {
      focusBlockDeferred(lastBlock.id, "end")
      return
    }
    await insertBlockRpc({
      parentId: effectiveParentForRoots,
      afterBlockId: lastId,
      kind: { type: "paragraph" },
      content: [],
      focusPos: "start",
    })
  }, [effectiveParentForRoots, effectiveRootIds, focusBlockDeferred, insertBlockRpc])

  const activePaperStock: PaperStock = doc.meta.paperStock ?? paperStock
  const isFullWidth = doc.meta.fullWidth ?? fullWidth

  const editorBody = (
    <div
      style={{ fontSize: `${fontSize}px` }}
      className={cn(
        "flex flex-col text-ink",
        compactNoteMode ? "leading-snug" : "leading-relaxed",
        FONT_FAMILY_CLASSES[fontFamily] ?? "font-hand",
      )}
    >
      {/* Find & Replace Slip Bar */}
      {findOpen && (
        <FindReplaceBar
          query={findQuery}
          replaceText={replaceText}
          matchCount={findMatches.length}
          activeMatchIndex={activeMatchIndex}
          onQueryChange={(q) => {
            setFindQuery(q)
            setActiveMatchIndex(0)
          }}
          onReplaceTextChange={setReplaceText}
          onPrev={() =>
            setActiveMatchIndex((i) =>
              findMatches.length ? (i - 1 + findMatches.length) % findMatches.length : 0,
            )
          }
          onNext={() =>
            setActiveMatchIndex((i) =>
              findMatches.length ? (i + 1) % findMatches.length : 0,
            )
          }
          onReplaceCurrent={handleReplaceCurrent}
          onReplaceAll={handleReplaceAll}
          onClose={() => {
            setFindOpen(false)
            setFindQuery("")
          }}
        />
      )}

      {/* Document Header (Title, Icon, Cover, Info Strip, Blank-doc Quick-start) */}
      {!compactNoteMode && (
        <DocHeader
          workspaceId={workspaceId}
          doc={doc}
          allDocs={allDocs}
          tags={tags}
          customPropertyDefs={customPropertyDefs}
          displayDocInfo={displayDocInfo}
          isEmptyDoc={isEmptyDoc}
          onUpdateMeta={handleUpdateMeta}
          onOpenDoc={onOpenDoc}
          onFocusFirstBlock={() => void handleFocusOrCreateFirstBlock()}
          onApplyTemplate={handleApplyTemplate}
        />
      )}

      {/* Block Tree */}
      <div className="flex flex-col gap-0.5">
        {effectiveRootIds.length === 0 ? (
          !creatingFirstBlock ? (
            <button
              type="button"
              data-testid="empty-editor-click-target"
              onClick={() => void handleFocusOrCreateFirstBlock()}
              className="w-full py-4 text-start text-sm italic text-pencil-text/65 hover:text-ink"
            >
              Click to start writing, or type &lsquo;/&rsquo; for commands...
            </button>
          ) : null
        ) : (
          renderSiblingList(effectiveRootIds, 0)
        )}
      </div>

      {/* Bottom click-to-append-paragraph area */}
      <div
        role="button"
        tabIndex={-1}
        aria-label="Add new paragraph"
        onClick={() => void handleAppendBlankParagraph()}
        className={cn(
          "cursor-text transition-colors",
          compactNoteMode ? "min-h-8" : "min-h-24",
        )}
      />

      {/* Incoming Backlinks Section */}
      {!compactNoteMode && displayBacklinks && (
        <BacklinksSection
          workspaceId={workspaceId}
          docId={doc.id}
          revision={doc.revision}
          onOpenDoc={onOpenDoc}
        />
      )}
    </div>
  )

  return (
    <div
      data-testid="page-editor"
      className={cn(
        "relative flex w-full flex-col",
        compactNoteMode ? "p-2" : "px-3 py-5 sm:px-6 sm:py-8",
      )}
    >
      {compactNoteMode ? (
        editorBody
      ) : (
        <Paper
          stock={activePaperStock}
          tilt={false}
          seed={doc.id}
          data-testid="page-editor-sheet"
          className={cn(
            "mx-auto w-full min-h-[75vh] px-6 py-6 transition-[max-width] duration-200 sm:px-10 sm:py-8",
            isFullWidth ? "max-w-6xl" : "max-w-3xl",
          )}
        >
          {editorBody}
        </Paper>
      )}

      {/* Floating Format Toolbar on Text Selection */}
      {selection && (
        <FormatToolbar
          selection={selection}
          initialMode={toolbarMode}
          onToggleMark={handleToggleMarkOnSelection}
          onApplyMarkPatch={handleApplyMarkPatchOnSelection}
          onTurnInto={(kind) => {
            handleUpdateBlock(selection.blockId, { kind }, true)
          }}
          onAddComment={handleAddCommentFromSelection}
          onClose={() => {
            setSelection(null)
            setToolbarMode("default")
          }}
        />
      )}

      {/* Dual-Pane Slash Command Menu */}
      {slashTrigger && (
        <SlashMenu
          query={slashTrigger.query}
          rect={slashTrigger.rect}
          onSelect={(item) => void handleSelectSlashItem(item)}
          onClose={() => setSlashTrigger(null)}
        />
      )}

      {/* Mention & Linked Doc Menu (`@` / `[[`) */}
      {mentionTrigger && (
        <MentionMenu
          query={mentionTrigger.query}
          trigger={mentionTrigger.trigger}
          rect={mentionTrigger.rect}
          allDocs={allDocs}
          currentDocId={doc.id}
          onSelect={(choice) => void handleSelectMention(choice)}
          onClose={() => setMentionTrigger(null)}
        />
      )}

      {/* Multi-Block Selection Batch Action Bar */}
      {selectedBlockIds.size > 0 && (
        <div
          data-testid="multi-select-batch-bar"
          className="fixed bottom-16 left-1/2 z-(--ll-z-popover) -translate-x-1/2 md:bottom-6"
        >
          <Paper
            stock="slip"
            tilt={false}
            className="flex flex-wrap items-center gap-1.5 border border-ink-you/60 px-3 py-2"
          >
            <span className="me-1 font-hand text-sm font-bold text-ink">
              {selectedBlockIds.size} block{selectedBlockIds.size === 1 ? "" : "s"} selected
            </span>
            <Button
              type="button"
              size="xs"
              variant="secondary"
              data-testid="batch-convert-database"
              onClick={() => void handleConvertBlocksToDatabase(Array.from(selectedBlockIds))}
            >
              <Icon name="table" size={13} />
              Convert to Database
            </Button>
            <Button
              type="button"
              size="xs"
              variant="outline"
              onClick={() =>
                handleBatchTurnInto({ type: "todoList", checked: false, collapsed: false })
              }
            >
              <Icon name="square-check" size={13} />
              To-dos
            </Button>
            <Button
              type="button"
              size="xs"
              variant="outline"
              onClick={() => void handleBatchDuplicate()}
            >
              <Icon name="copy" size={13} />
              Duplicate
            </Button>
            <Button
              type="button"
              size="xs"
              variant="destructive"
              onClick={() => void handleBatchDelete()}
            >
              <Icon name="trash" size={13} />
              Delete
            </Button>
            <Button
              type="button"
              size="icon-xs"
              variant="ghost"
              aria-label="Clear selection"
              onClick={() => setSelectedBlockIds(new Set())}
            >
              <Icon name="x" size={13} />
            </Button>
          </Paper>
        </div>
      )}

      {/* Mobile Sticky Bottom Formatting Toolbar */}
      {!compactNoteMode && (
        <MobileFormatToolbar
          canUndo={canUndo}
          canRedo={canRedo}
          onBold={() => applyMobileMark("bold")}
          onItalic={() => applyMobileMark("italic")}
          onHighlight={() => applyMobileMark("highlight")}
          onToggleTodo={() => {
            const targetId = activeBlockId ?? visibleEntries[0]?.id
            if (!targetId) return
            const blk = docRef.current.blocks[targetId]
            if (!blk) return
            handleUpdateBlock(
              targetId,
              {
                kind:
                  blk.kind.type === "todoList"
                    ? { type: "paragraph" }
                    : { type: "todoList", checked: false, collapsed: false },
              },
              true,
            )
          }}
          onCycleHeading={() => {
            const targetId = activeBlockId ?? visibleEntries[0]?.id
            if (!targetId) return
            const blk = docRef.current.blocks[targetId]
            if (!blk) return
            const nextLevel =
              blk.kind.type === "heading" ? (blk.kind.level >= 3 ? 0 : blk.kind.level + 1) : 1
            handleUpdateBlock(
              targetId,
              {
                kind:
                  nextLevel === 0
                    ? { type: "paragraph" }
                    : { type: "heading", level: nextLevel, collapsed: false },
              },
              true,
            )
          }}
          onOpenSlash={() => {
            const targetId = activeBlockId ?? visibleEntries[0]?.id
            if (!targetId) return
            const handle = handlesRef.current.get(targetId)
            const blk = docRef.current.blocks[targetId]
            if (!blk) return
            const len = spansToPlainText(blk.content).length
            const withSlash = replaceTextRange(blk.content, len, len, "/")
            handleUpdateBlock(targetId, { content: withSlash }, true)
            setSlashTrigger({
              blockId: targetId,
              triggerOffset: len,
              query: "",
              rect: handle?.getCaretRect() ?? { top: 220, left: 24 },
            })
          }}
          onIndent={() => {
            const targetId = activeBlockId ?? visibleEntries[0]?.id
            if (targetId) void handleIndentBlock(targetId)
          }}
          onOutdent={() => {
            const targetId = activeBlockId ?? visibleEntries[0]?.id
            if (targetId) void handleOutdentBlock(targetId)
          }}
          onUndo={() => void onUndo()}
          onRedo={() => void onRedo()}
        />
      )}
    </div>
  )
}
