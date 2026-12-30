import type { MindmapLayout, MindmapNode, MindmapStyle, XYWH } from "@/api/types"
import type {
  MindmapBranch,
  MindmapLayoutResult,
  MindmapNodeBox,
} from "@/features/edgeless/types"
import { clamp, createId } from "@/features/edgeless/geometry"

const ROOT_H_GAP = 68
const CHILD_H_GAP = 52
const ROOT_V_GAP = 24
const CHILD_V_GAP = 16

function stylePalette(style: MindmapStyle): [string, readonly string[]] {
  switch (style) {
    case "one":
      return [
        "#df6b3c",
        ["#df6b3c", "#2c4f9e", "#3b7a4b", "#8f6fd6", "#2fb1a3", "#f59a2f", "#e8483a", "#4aa8e8"],
      ]
    case "two":
      return [
        "#2c4f9e",
        ["#2c4f9e", "#2fb1a3", "#df6b3c", "#3b7a4b", "#8f6fd6", "#c2412d", "#4aa8e8", "#f59a2f"],
      ]
    case "three":
      return [
        "#3b7a4b",
        ["#3b7a4b", "#2fb1a3", "#5db85c", "#a4502a", "#2c4f9e", "#df6b3c", "#8f6fd6", "#c2412d"],
      ]
    case "four":
      return [
        "#8f6fd6",
        ["#8f6fd6", "#e8483a", "#f59a2f", "#2fb1a3", "#4aa8e8", "#f38bb8", "#5db85c", "#2c4f9e"],
      ]
  }
}

export function measureNodeSize(text: string, depth: number): [number, number] {
  const [charW, padX, minW, maxW, baseH, lineH] =
    depth === 0
      ? [9.5, 48, 136, 320, 48, 22]
      : depth === 1
        ? [8.5, 36, 108, 268, 38, 20]
        : [7.8, 28, 88, 240, 32, 18]

  const lines = text.split("\n")
  let maxChars = 0
  for (const line of lines) {
    if (line.length > maxChars) maxChars = line.length
  }
  const innerMax = Math.max(40, maxW - padX)
  const width = clamp(maxChars * charW + padX, minW, maxW)

  let totalLines = 0
  for (const line of lines) {
    const wrapped = Math.max(1, Math.ceil((line.length * charW) / innerMax))
    totalLines += wrapped
  }
  const height = baseH + Math.max(0, totalLines - 1) * lineH
  return [width, height]
}

interface MeasuredSubtree {
  node: MindmapNode
  width: number
  height: number
  subtreeHeight: number
  children: MeasuredSubtree[]
}

function measureSubtree(node: MindmapNode, depth: number): MeasuredSubtree {
  const [width, height] = measureNodeSize(node.text, depth)
  if (node.collapsed || node.children.length === 0) {
    return { node, width, height, subtreeHeight: height, children: [] }
  }
  const vGap = depth === 0 ? ROOT_V_GAP : CHILD_V_GAP
  const measured = node.children.map((c) => measureSubtree(c, depth + 1))
  const stackH =
    measured.reduce((s, c) => s + c.subtreeHeight, 0) +
    vGap * Math.max(0, measured.length - 1)
  return {
    node,
    width,
    height,
    subtreeHeight: Math.max(height, stackH),
    children: measured,
  }
}

function formatBranchPath(
  parent: XYWH,
  child: XYWH,
  side: "root" | "right" | "left",
  style: MindmapStyle,
): string {
  const sx = side === "left" ? parent.x : parent.x + parent.w
  const sy = parent.y + parent.h * 0.5
  const ex = side === "left" ? child.x + child.w : child.x
  const ey = child.y + child.h * 0.5

  if (style === "one" || style === "three") {
    const dx = ex - sx
    const c1x = sx + dx * 0.52
    const c2x = ex - dx * 0.48
    return `M ${sx.toFixed(1)} ${sy.toFixed(1)} C ${c1x.toFixed(1)} ${sy.toFixed(1)}, ${c2x.toFixed(1)} ${ey.toFixed(1)}, ${ex.toFixed(1)} ${ey.toFixed(1)}`
  }
  const midX = (sx + ex) * 0.5
  return `M ${sx.toFixed(1)} ${sy.toFixed(1)} L ${midX.toFixed(1)} ${sy.toFixed(1)} L ${midX.toFixed(1)} ${ey.toFixed(1)} L ${ex.toFixed(1)} ${ey.toFixed(1)}`
}

function placeSubtree(
  subtree: MeasuredSubtree,
  parentBox: XYWH,
  parentId: string,
  depth: number,
  side: "root" | "right" | "left",
  style: MindmapStyle,
  slotTopY: number,
  inheritedColor: string,
  nodesOut: MindmapNodeBox[],
  branchesOut: MindmapBranch[],
): void {
  const hGap = depth === 1 ? ROOT_H_GAP : CHILD_H_GAP
  const x =
    side === "left" ? parentBox.x - hGap - subtree.width : parentBox.x + parentBox.w + hGap
  const centerY = slotTopY + subtree.subtreeHeight * 0.5
  const y = centerY - subtree.height * 0.5
  const rect: XYWH = { x, y, w: subtree.width, h: subtree.height }
  const color = subtree.node.color ?? inheritedColor

  nodesOut.push({
    id: subtree.node.id,
    text: subtree.node.text,
    xywh: rect,
    depth,
    side,
    collapsed: subtree.node.collapsed,
    hasChildren: subtree.node.children.length > 0,
    color,
  })
  branchesOut.push({
    fromId: parentId,
    toId: subtree.node.id,
    svgPath: formatBranchPath(parentBox, rect, side, style),
    color,
  })

  if (subtree.children.length === 0) return
  const childrenTotalH =
    subtree.children.reduce((s, c) => s + c.subtreeHeight, 0) +
    CHILD_V_GAP * Math.max(0, subtree.children.length - 1)
  let cursorY = centerY - childrenTotalH * 0.5
  for (const child of subtree.children) {
    placeSubtree(
      child,
      rect,
      subtree.node.id,
      depth + 1,
      side,
      style,
      cursorY,
      color,
      nodesOut,
      branchesOut,
    )
    cursorY += child.subtreeHeight + CHILD_V_GAP
  }
}

/**
 * Deterministic mindmap layout matching `crates/la-canvas/src/mindmap.rs`.
 * Positions the laid-out tree inside `elementBounds` (anchoring bounds.x/y to element xywh.x/y).
 */
export function layoutMindmap(
  root: MindmapNode,
  elementOrigin: [number, number],
  layout: MindmapLayout,
  style: MindmapStyle,
): MindmapLayoutResult {
  const [rootDefaultColor, branchColors] = stylePalette(style)
  const [rootW, rootH] = measureNodeSize(root.text, 0)
  const rootRect: XYWH = { x: 0, y: 0, w: rootW, h: rootH }
  const rootColor = root.color ?? rootDefaultColor

  const nodes: MindmapNodeBox[] = [
    {
      id: root.id,
      text: root.text,
      xywh: rootRect,
      depth: 0,
      side: "root",
      collapsed: root.collapsed,
      hasChildren: root.children.length > 0,
      color: rootColor,
    },
  ]
  const branches: MindmapBranch[] = []

  if (!root.collapsed && root.children.length > 0) {
    const rightChildren: [number, MeasuredSubtree][] = []
    const leftChildren: [number, MeasuredSubtree][] = []

    root.children.forEach((child, idx) => {
      const m = measureSubtree(child, 1)
      if (layout === "right") rightChildren.push([idx, m])
      else if (layout === "left") leftChildren.push([idx, m])
      else if (idx % 2 === 0) rightChildren.push([idx, m])
      else leftChildren.push([idx, m])
    })

    const rootCy = rootRect.y + rootRect.h * 0.5
    const groups: ["right" | "left", [number, MeasuredSubtree][]][] = [
      ["right", rightChildren],
      ["left", leftChildren],
    ]
    for (const [side, list] of groups) {
      if (list.length === 0) continue
      const totalH =
        list.reduce((s, [, c]) => s + c.subtreeHeight, 0) +
        ROOT_V_GAP * Math.max(0, list.length - 1)
      let cursorY = rootCy - totalH * 0.5
      for (const [origIdx, child] of list) {
        const accent = branchColors[origIdx % branchColors.length]
        placeSubtree(
          child,
          rootRect,
          root.id,
          1,
          side,
          style,
          cursorY,
          accent,
          nodes,
          branches,
        )
        cursorY += child.subtreeHeight + ROOT_V_GAP
      }
    }
  }

  let minX = rootRect.x
  let minY = rootRect.y
  let maxX = rootRect.x + rootRect.w
  let maxY = rootRect.y + rootRect.h
  for (const n of nodes) {
    minX = Math.min(minX, n.xywh.x)
    minY = Math.min(minY, n.xywh.y)
    maxX = Math.max(maxX, n.xywh.x + n.xywh.w)
    maxY = Math.max(maxY, n.xywh.y + n.xywh.h)
  }

  // Shift so laid-out top-left aligns with elementOrigin [xywh.x, xywh.y]
  const shiftX = elementOrigin[0] - minX
  const shiftY = elementOrigin[1] - minY
  const shiftedNodes = nodes.map((n) => ({
    ...n,
    xywh: { x: n.xywh.x + shiftX, y: n.xywh.y + shiftY, w: n.xywh.w, h: n.xywh.h },
  }))
  const boxMap = new Map(shiftedNodes.map((n) => [n.id, n]))
  const shiftedBranches: MindmapBranch[] = branches.map((b) => {
    const parent = boxMap.get(b.fromId)
    const child = boxMap.get(b.toId)
    if (!parent || !child) return b
    return {
      ...b,
      svgPath: formatBranchPath(parent.xywh, child.xywh, child.side, style),
    }
  })

  return {
    nodes: shiftedNodes,
    branches: shiftedBranches,
    bounds: {
      x: elementOrigin[0],
      y: elementOrigin[1],
      w: maxX - minX,
      h: maxY - minY,
    },
  }
}

// -----------------------------------------------------------------------------
// Immutable Mindmap Tree Mutations
// -----------------------------------------------------------------------------

function cloneTree(node: MindmapNode): MindmapNode {
  return {
    ...node,
    children: node.children.map(cloneTree),
  }
}

function findMut(node: MindmapNode, id: string): MindmapNode | null {
  if (node.id === id) return node
  for (const child of node.children) {
    const found = findMut(child, id)
    if (found) return found
  }
  return null
}

function subtreeContains(node: MindmapNode, targetId: string): boolean {
  if (node.id === targetId) return true
  return node.children.some((c) => subtreeContains(c, targetId))
}

function extractNode(parent: MindmapNode, targetId: string): MindmapNode | null {
  const idx = parent.children.findIndex((c) => c.id === targetId)
  if (idx !== -1) {
    const [removed] = parent.children.splice(idx, 1)
    return removed
  }
  for (const child of parent.children) {
    const removed = extractNode(child, targetId)
    if (removed) return removed
  }
  return null
}

export function addMindmapChild(
  root: MindmapNode,
  parentId: string,
  text = "New Idea",
): { root: MindmapNode; createdId: string | null } {
  const next = cloneTree(root)
  const parent = findMut(next, parentId)
  if (!parent) return { root, createdId: null }
  const createdId = createId()
  parent.collapsed = false
  parent.children.push({
    id: createdId,
    text,
    collapsed: false,
    color: null,
    children: [],
  })
  return { root: next, createdId }
}

export function addMindmapSibling(
  root: MindmapNode,
  siblingId: string,
  text = "New Branch",
): { root: MindmapNode; createdId: string | null } {
  if (root.id === siblingId) {
    // Pressing Enter on root gracefully adds a child branch
    return addMindmapChild(root, root.id, text)
  }
  const next = cloneTree(root)
  let createdId: string | null = null
  const insertAfter = (parent: MindmapNode): boolean => {
    const idx = parent.children.findIndex((c) => c.id === siblingId)
    if (idx !== -1) {
      createdId = createId()
      parent.children.splice(idx + 1, 0, {
        id: createdId,
        text,
        collapsed: false,
        color: null,
        children: [],
      })
      return true
    }
    return parent.children.some(insertAfter)
  }
  insertAfter(next)
  return { root: createdId ? next : root, createdId }
}

export function deleteMindmapNode(
  root: MindmapNode,
  nodeId: string,
): { root: MindmapNode; deleted: boolean } {
  if (root.id === nodeId) return { root, deleted: false }
  const next = cloneTree(root)
  const removed = extractNode(next, nodeId)
  return { root: removed ? next : root, deleted: removed !== null }
}

export function reparentMindmapNode(
  root: MindmapNode,
  nodeId: string,
  newParentId: string,
): { root: MindmapNode; moved: boolean } {
  if (root.id === nodeId || nodeId === newParentId) return { root, moved: false }
  const next = cloneTree(root)
  const src = findMut(next, nodeId)
  if (!src || subtreeContains(src, newParentId)) return { root, moved: false }
  const target = findMut(next, newParentId)
  if (!target) return { root, moved: false }
  const extracted = extractNode(next, nodeId)
  if (!extracted) return { root, moved: false }
  target.collapsed = false
  target.children.push(extracted)
  return { root: next, moved: true }
}

export function toggleMindmapCollapse(root: MindmapNode, nodeId: string): MindmapNode {
  const next = cloneTree(root)
  const target = findMut(next, nodeId)
  if (!target) return root
  target.collapsed = !target.collapsed
  return next
}

export function updateMindmapNodeText(
  root: MindmapNode,
  nodeId: string,
  text: string,
): MindmapNode {
  const next = cloneTree(root)
  const target = findMut(next, nodeId)
  if (!target) return root
  target.text = text
  return next
}

export function countMindmapNodes(node: MindmapNode): number {
  return 1 + node.children.reduce((acc, c) => acc + countMindmapNodes(c), 0)
}

export function createStarterMindmapRoot(): MindmapNode {
  return {
    id: createId(),
    text: "Central Topic",
    collapsed: false,
    color: "#df6b3c",
    children: [
      {
        id: createId(),
        text: "Key Idea A",
        collapsed: false,
        color: "#2c4f9e",
        children: [
          { id: createId(), text: "Detail 1", collapsed: false, color: null, children: [] },
          { id: createId(), text: "Detail 2", collapsed: false, color: null, children: [] },
        ],
      },
      {
        id: createId(),
        text: "Key Idea B",
        collapsed: false,
        color: "#3b7a4b",
        children: [
          { id: createId(), text: "Next Step", collapsed: false, color: null, children: [] },
        ],
      },
    ],
  }
}

// -----------------------------------------------------------------------------
// Outline & XMind Import Parsers (Parity with `crates/la-io/src/mindmap.rs`)
// -----------------------------------------------------------------------------

export function parseOutlineToMindmap(outlineText: string): MindmapNode {
  const lines = outlineText
    .replace(/\r\n/g, "\n")
    .split("\n")
    .filter((l) => l.trim().length > 0)

  if (lines.length === 0) {
    return { id: createId(), text: "Mindmap", collapsed: false, color: null, children: [] }
  }

  interface ParsedItem {
    depth: number
    node: MindmapNode
  }

  const items: ParsedItem[] = []
  let hasHeadings = false
  for (const raw of lines) {
    const headingMatch = /^\s*(#{1,6})\s+(.+)$/.exec(raw)
    if (headingMatch) {
      hasHeadings = true
      items.push({
        depth: headingMatch[1].length - 1,
        node: {
          id: createId(),
          text: headingMatch[2].trim(),
          collapsed: false,
          color: null,
          children: [],
        },
      })
      continue
    }
    const expanded = raw.replace(/\t/g, "  ")
    const leadingSpaces = expanded.length - expanded.trimStart().length
    const stripped = expanded
      .trim()
      .replace(/^[-*+•]\s+/, "")
      .replace(/^\d+[.)]\s+/, "")
      .trim()
    if (!stripped) continue
    const baseDepth = Math.floor(leadingSpaces / 2)
    items.push({
      depth: hasHeadings ? baseDepth + 1 : baseDepth,
      node: {
        id: createId(),
        text: stripped,
        collapsed: false,
        color: null,
        children: [],
      },
    })
  }

  if (items.length === 0) {
    return { id: createId(), text: "Mindmap", collapsed: false, color: null, children: [] }
  }

  const minDepth = Math.min(...items.map((i) => i.depth))
  const topRoots: MindmapNode[] = []
  const stack: ParsedItem[] = []

  for (const item of items) {
    const normDepth = item.depth - minDepth
    while (stack.length > 0 && stack[stack.length - 1].depth >= normDepth) {
      stack.pop()
    }
    if (stack.length === 0) {
      topRoots.push(item.node)
    } else {
      stack[stack.length - 1].node.children.push(item.node)
    }
    stack.push({ depth: normDepth, node: item.node })
  }

  if (topRoots.length === 1) return topRoots[0]
  return {
    id: createId(),
    text: "Imported Mindmap",
    collapsed: false,
    color: null,
    children: topRoots,
  }
}

interface XMindTopic {
  title?: string
  children?: {
    attached?: XMindTopic[]
    detached?: XMindTopic[]
  }
}

function convertXmindTopic(topic: XMindTopic): MindmapNode {
  const attached = topic.children?.attached ?? []
  const detached = topic.children?.detached ?? []
  return {
    id: createId(),
    text: (topic.title ?? "Topic").trim() || "Topic",
    collapsed: false,
    color: null,
    children: [...attached, ...detached].map(convertXmindTopic),
  }
}

async function inflateRawBytes(compressed: Uint8Array): Promise<Uint8Array> {
  if (typeof DecompressionStream === "undefined") {
    throw new Error("DecompressionStream unavailable for compressed .xmind entry")
  }
  const stream = new DecompressionStream("deflate-raw")
  const writer = stream.writable.getWriter()
  const copy = new Uint8Array(compressed.byteLength)
  copy.set(compressed)
  await writer.write(copy)
  await writer.close()
  const out = await new Response(stream.readable).arrayBuffer()
  return new Uint8Array(out)
}

async function extractZipEntryText(
  buffer: ArrayBuffer,
  targetName: string,
): Promise<string | null> {
  const view = new DataView(buffer)
  const bytes = new Uint8Array(buffer)
  const decoder = new TextDecoder("utf-8")

  // Locate End of Central Directory (signature 0x06054b50)
  let eocdOffset = -1
  for (let i = bytes.length - 22; i >= Math.max(0, bytes.length - 65558); i--) {
    if (view.getUint32(i, true) === 0x06054b50) {
      eocdOffset = i
      break
    }
  }
  if (eocdOffset === -1) return null

  const cdEntries = view.getUint16(eocdOffset + 10, true)
  const cdOffset = view.getUint32(eocdOffset + 16, true)
  let cursor = cdOffset

  for (let i = 0; i < cdEntries; i++) {
    if (cursor + 46 > bytes.length || view.getUint32(cursor, true) !== 0x02014b50) break
    const method = view.getUint16(cursor + 10, true)
    const compSize = view.getUint32(cursor + 20, true)
    const nameLen = view.getUint16(cursor + 28, true)
    const extraLen = view.getUint16(cursor + 30, true)
    const commentLen = view.getUint16(cursor + 32, true)
    const localHeaderOffset = view.getUint32(cursor + 42, true)
    const name = decoder.decode(bytes.subarray(cursor + 46, cursor + 46 + nameLen))
    cursor += 46 + nameLen + extraLen + commentLen

    if (name !== targetName) continue
    const lNameLen = view.getUint16(localHeaderOffset + 26, true)
    const lExtraLen = view.getUint16(localHeaderOffset + 28, true)
    const dataStart = localHeaderOffset + 30 + lNameLen + lExtraLen
    const slice = bytes.subarray(dataStart, dataStart + compSize)
    if (method === 0) {
      return decoder.decode(slice)
    }
    if (method === 8) {
      const inflated = await inflateRawBytes(slice)
      return decoder.decode(inflated)
    }
  }
  return null
}

/**
 * Parse an `.xmind` ZIP archive (`content.json`) or plain JSON/outline text into a `MindmapNode` tree.
 */
export async function parseXmindOrOutlineFile(file: File): Promise<MindmapNode> {
  const lower = file.name.toLowerCase()
  if (lower.endsWith(".xmind") || lower.endsWith(".zip")) {
    const buf = await file.arrayBuffer()
    const contentJson = await extractZipEntryText(buf, "content.json")
    if (contentJson) {
      const parsed = JSON.parse(contentJson) as
        | Array<{ rootTopic?: XMindTopic }>
        | { rootTopic?: XMindTopic }
      const rootTopic = Array.isArray(parsed) ? parsed[0]?.rootTopic : parsed.rootTopic
      if (rootTopic) return convertXmindTopic(rootTopic)
    }
    throw new Error("Could not locate valid content.json inside XMind archive")
  }
  const text = await file.text()
  if (lower.endsWith(".json")) {
    try {
      const parsed = JSON.parse(text) as
        | Array<{ rootTopic?: XMindTopic }>
        | { rootTopic?: XMindTopic; text?: string; children?: MindmapNode[] }
      if (Array.isArray(parsed) && parsed[0]?.rootTopic) {
        return convertXmindTopic(parsed[0].rootTopic)
      }
      if (!Array.isArray(parsed) && parsed.rootTopic) {
        return convertXmindTopic(parsed.rootTopic)
      }
    } catch {
      // Fall through to outline parser
    }
  }
  return parseOutlineToMindmap(text)
}
