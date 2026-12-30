import type * as React from "react"
import { icons, resolveIconName, type IconName } from "@/lib/ink/art/icons"
import { Icon } from "@/components/ui/icon"
import type {
  Block,
  BlockId,
  Doc,
  DocId,
  DocSummary,
  EdgelessElement,
  PaperStock,
} from "@/api/types"

/**
 * Maps common icon names (including backend-seeded names like "book", "compass", "kanban")
 * to guaranteed registered keys in `apps/web/src/lib/ink/art/icons/`.
 */
const ICON_FALLBACK_MAP: Record<string, IconName> = {
  book: "book-open",
  compass: "map",
  kanban: "layout-dashboard",
  database: "table",
  journal: "calendar",
  graph: "git-branch",
  network: "git-branch",
  whiteboard: "frame",
  canvas: "frame",
  note: "file-text",
  document: "file-text",
  doc: "file-text",
  page: "file-text",
  pin: "bookmark",
  layers: "layout-grid",
  filter: "list-filter",
  funnel: "list-filter",
  home: "house",
  "trash-2": "trash",
  history: "rotate-ccw-clock",
  edit: "pencil",
  "edit-2": "pencil",
  pen: "pencil",
  columns: "layout-dashboard",
  "columns-2": "layout-dashboard",
  sidebar: "panel-left",
  "sidebar-open": "panel-left-open",
  "sidebar-close": "panel-left-close",
  help: "circle-question-mark",
  alert: "triangle-alert",
  warning: "triangle-alert",
  comment: "message-square",
  comments: "message-circle",
  keyboard: "command",
  shortcuts: "command",
  export: "download",
  import: "upload",
  template: "clipboard",
  templates: "clipboard",
  star: "star",
  favorite: "star",
  tag: "tag",
  tags: "tag",
  folder: "folder",
  "folder-open": "folder-open",
  sparkles: "sparkles",
  table: "table",
  calendar: "calendar",
  check: "check",
  pencil: "pencil",
}

const VALID_ICON_SET = new Set<string>(Object.keys(icons))

/**
 * Detects whether a doc icon string is a user-chosen Unicode emoji/symbol rather than an icon ID.
 */
export function isEmojiIcon(icon: string | null | undefined): boolean {
  if (!icon) return false
  const trimmed = icon.trim()
  if (!trimmed || trimmed.length > 8) return false
  // Non-ASCII characters (emoji / symbols)
  return /[^\x20-\x7E]/.test(trimmed)
}

/**
 * Resolves any string into a 100% guaranteed registered Looseleaf `IconName` (zero `data-missing`).
 */
export function safeIconName(
  icon: string | null | undefined,
  fallback: IconName = "file-text",
): IconName {
  if (!icon) return fallback
  const trimmed = icon.trim().toLowerCase()
  if (!trimmed) return fallback

  if (VALID_ICON_SET.has(trimmed)) {
    return trimmed as IconName
  }

  const mapped = ICON_FALLBACK_MAP[trimmed]
  if (mapped && VALID_ICON_SET.has(mapped)) {
    return mapped
  }

  const resolved = resolveIconName(trimmed)
  if (VALID_ICON_SET.has(resolved)) {
    return resolved as IconName
  }

  return VALID_ICON_SET.has(fallback) ? fallback : "file-text"
}

export function DocIcon({
  icon,
  fallback = "file-text",
  size = 16,
  className,
}: {
  icon: string | null | undefined
  fallback?: IconName
  size?: number
  className?: string
}): React.JSX.Element {
  if (isEmojiIcon(icon)) {
    return (
      <span
        aria-hidden="true"
        className={className}
        style={{
          fontSize: `${Math.max(12, size)}px`,
          lineHeight: 1,
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          width: `${size}px`,
          height: `${size}px`,
          flexShrink: 0,
        }}
      >
        {icon?.trim()}
      </span>
    )
  }
  return <Icon name={safeIconName(icon, fallback)} size={size} className={className} />
}

export const TAG_COLOR_SWATCHES: ReadonlyArray<{ name: string; hex: string }> = [
  { name: "Tomato", hex: "#e8483a" },
  { name: "Tangerine", hex: "#f59a2f" },
  { name: "Marker", hex: "#df6b3c" },
  { name: "Lemon", hex: "#d4b344" },
  { name: "Grass", hex: "#3b7a4b" },
  { name: "Teal", hex: "#2fb1a3" },
  { name: "Sky", hex: "#2c4f9e" },
  { name: "Grape", hex: "#8f6fd6" },
  { name: "Bubblegum", hex: "#d95b8f" },
]

export const PAPER_STOCK_CHOICES: ReadonlyArray<{
  stock: PaperStock
  label: string
  description: string
  swatchBg: string
  swatchPattern?: string
}> = [
  {
    stock: "paper",
    label: "Cream Paper",
    description: "Warm cold-press notebook sheet",
    swatchBg: "var(--ll-paper)",
  },
  {
    stock: "card",
    label: "Cardstock",
    description: "Heavy unruled art card",
    swatchBg: "var(--ll-paper-shade)",
  },
  {
    stock: "index-card",
    label: "Index Card",
    description: "Red header rule & blue lines",
    swatchBg: "var(--ll-card)",
    swatchPattern: "repeating-linear-gradient(to bottom, transparent 0 7px, var(--ll-rule-blue) 7px 8px)",
  },
  {
    stock: "graph",
    label: "Graph Grid",
    description: "Fine engineering graph squares",
    swatchBg: "var(--ll-graph)",
    swatchPattern:
      "linear-gradient(to right, color-mix(in srgb, var(--ll-check-rule) 40%, transparent) 1px, transparent 1px), linear-gradient(to bottom, color-mix(in srgb, var(--ll-check-rule) 40%, transparent) 1px, transparent 1px)",
  },
  {
    stock: "dot-grid",
    label: "Dot Grid",
    description: "Subtle bullet-journal dots",
    swatchBg: "var(--ll-graph)",
    swatchPattern: "radial-gradient(circle, var(--ll-pencil-mark) 1px, transparent 1.2px)",
  },
  {
    stock: "pad",
    label: "Order Pad",
    description: "Yellow-cream legal memo pad",
    swatchBg: "var(--ll-pad)",
    swatchPattern: "repeating-linear-gradient(to bottom, transparent 0 8px, var(--ll-pad-rule) 8px 9px)",
  },
  {
    stock: "ledger",
    label: "Green Ledger",
    description: "Classic accounting sheet",
    swatchBg: "var(--ll-check)",
    swatchPattern: "repeating-linear-gradient(to bottom, transparent 0 7px, var(--ll-check-rule) 7px 8px)",
  },
  {
    stock: "parchment",
    label: "Parchment",
    description: "Deckle-edged kraft archival leaf",
    swatchBg: "var(--ll-kraft)",
  },
]

export const CURATED_DOC_ICONS: ReadonlyArray<IconName> = [
  "file-text",
  "book-open",
  "sparkles",
  "map",
  "frame",
  "table",
  "layout-dashboard",
  "calendar",
  "pencil",
  "lightbulb",
  "code",
  "git-branch",
  "bookmark",
  "star",
  "flag",
  "folder",
  "clipboard",
  "tag",
  "heart",
  "globe",
  "calculator",
  "camera",
  "music",
  "inbox",
]

export function todayIsoDate(): string {
  const now = new Date()
  const y = now.getFullYear()
  const m = String(now.getMonth() + 1).padStart(2, "0")
  const d = String(now.getDate()).padStart(2, "0")
  return `${y}-${m}-${d}`
}

export function formatIsoDate(date: Date): string {
  const y = date.getFullYear()
  const m = String(date.getMonth() + 1).padStart(2, "0")
  const d = String(date.getDate()).padStart(2, "0")
  return `${y}-${m}-${d}`
}

export function formatRelativeDate(iso: string | null | undefined): string {
  if (!iso) return "—"
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  const diffMs = Date.now() - d.getTime()
  const mins = Math.floor(diffMs / 60000)
  if (mins < 1) return "just now"
  if (mins < 60) return `${mins}m ago`
  const hours = Math.floor(mins / 60)
  if (hours < 24) return `${hours}h ago`
  const days = Math.floor(hours / 24)
  if (days < 7) return `${days}d ago`
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" })
}

export function formatFullDateTime(iso: string | null | undefined): string {
  if (!iso) return "—"
  const d = new Date(iso)
  if (Number.isNaN(d.getTime())) return iso
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
    hour: "numeric",
    minute: "2-digit",
  })
}

export interface OutlineHeading {
  blockId: BlockId
  level: number
  text: string
}

export function extractDocHeadings(doc: Doc): OutlineHeading[] {
  const out: OutlineHeading[] = []
  const visited = new Set<string>()

  const visit = (id: BlockId) => {
    if (visited.has(id)) return
    visited.add(id)
    const block: Block | undefined = doc.blocks[id]
    if (!block) return
    if (block.kind.type === "heading") {
      const text = block.content.map((s) => s.text).join("").trim()
      if (text) {
        out.push({ blockId: block.id, level: block.kind.level, text })
      }
    }
    for (const childId of block.children) {
      visit(childId)
    }
  }

  for (const rid of doc.rootBlockIds) {
    visit(rid)
  }
  return out
}

export interface FrameEntry {
  elementId: string
  title: string
  order: number
  preset: string
  element: EdgelessElement
}

export function extractDocFrames(doc: Doc): FrameEntry[] {
  const frames: FrameEntry[] = []
  for (const el of Object.values(doc.elements)) {
    if (el.kind.type === "frame") {
      frames.push({
        elementId: el.id,
        title: el.kind.title || "Untitled Frame",
        order: el.kind.order,
        preset: el.kind.preset,
        element: el,
      })
    }
  }
  frames.sort((a, b) => a.order - b.order || a.title.localeCompare(b.title))
  return frames
}

export function extractOutgoingDocLinks(doc: Doc, allDocs: DocSummary[]): DocSummary[] {
  const foundIds = new Set<DocId>()
  const byTitle = new Map<string, DocId>()
  for (const d of allDocs) {
    if (d.id !== doc.id) {
      byTitle.set(d.title.trim().toLowerCase(), d.id)
    }
  }

  for (const block of Object.values(doc.blocks)) {
    if (block.kind.type === "embedDoc" && block.kind.targetDocId !== doc.id) {
      foundIds.add(block.kind.targetDocId)
    }
    let fullText = ""
    for (const span of block.content) {
      if (span.marks.docRef && span.marks.docRef !== doc.id) {
        foundIds.add(span.marks.docRef)
      }
      fullText += span.text
    }
    const wikiRe = /\[\[([^\]]+)\]\]/g
    let m: RegExpExecArray | null
    while ((m = wikiRe.exec(fullText))) {
      const targetTitle = m[1].trim().toLowerCase()
      const matched = byTitle.get(targetTitle)
      if (matched) foundIds.add(matched)
    }
  }

  return allDocs.filter((d) => foundIds.has(d.id))
}

export function extractDatabaseIds(doc: Doc): string[] {
  const ids = new Set<string>()
  for (const block of Object.values(doc.blocks)) {
    if (block.kind.type === "database") {
      ids.add(block.kind.databaseId)
    }
  }
  return [...ids]
}

export function downloadTextFile(filename: string, content: string, mime = "text/plain;charset=utf-8"): void {
  const blob = new Blob([content], { type: mime })
  const url = URL.createObjectURL(blob)
  const a = document.createElement("a")
  a.href = url
  a.download = filename
  document.body.appendChild(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}

export function downloadBase64File(filename: string, base64: string, mime = "application/octet-stream"): void {
  const binary = atob(base64)
  const bytes = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i)
  }
  const blob = new Blob([bytes], { type: mime })
  const url = URL.createObjectURL(blob)
  const a = document.createElement("a")
  a.href = url
  a.download = filename
  document.body.appendChild(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}

export function bytesToBase64(bytes: Uint8Array): string {
  let binary = ""
  const chunkSize = 0x8000
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize))
  }
  return btoa(binary)
}

/**
 * Safely splits an FTS5 snippet containing `<mark>...</mark>` into plain text & highlighted segments
 * without using `dangerouslySetInnerHTML`.
 */
export function parseHighlightSnippet(snippet: string): Array<{ text: string; mark: boolean }> {
  const parts: Array<{ text: string; mark: boolean }> = []
  const re = /<mark>(.*?)<\/mark>/gi
  let lastIndex = 0
  let match: RegExpExecArray | null
  while ((match = re.exec(snippet))) {
    if (match.index > lastIndex) {
      parts.push({ text: snippet.slice(lastIndex, match.index), mark: false })
    }
    parts.push({ text: match[1], mark: true })
    lastIndex = match.index + match[0].length
  }
  if (lastIndex < snippet.length) {
    parts.push({ text: snippet.slice(lastIndex), mark: false })
  }
  return parts
}

export function isMacPlatform(): boolean {
  if (typeof navigator === "undefined") return false
  return /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent)
}
