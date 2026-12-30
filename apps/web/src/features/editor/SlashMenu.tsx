import * as React from "react"
import { Paper } from "@/components/ui/paper"
import { Icon } from "@/components/ui/icon"
import type { IconName } from "@/lib/ink/art/icons"
import { cn } from "@/lib/utils"
import type { SlashCategory, SlashCommandItem } from "./types"

const CATEGORIES: readonly { id: SlashCategory; label: string; icon: IconName }[] = [
  { id: "All", label: "All", icon: "sparkles" },
  { id: "Basic", label: "Basic", icon: "file-text" },
  { id: "Lists", label: "Lists", icon: "list" },
  { id: "Code & Math", label: "Code & Math", icon: "code" },
  { id: "Media", label: "Media", icon: "image" },
  { id: "Database", label: "Database", icon: "table" },
  { id: "Embeds", label: "Embeds", icon: "frame" },
  { id: "Date & Actions", label: "Date & Actions", icon: "calendar" },
]

export const SLASH_COMMANDS: readonly SlashCommandItem[] = [
  // Basic
  {
    id: "paragraph",
    title: "Text",
    description: "Plain Looseleaf paragraph",
    category: "Basic",
    icon: "file-text",
    keywords: ["text", "paragraph", "p", "plain"],
    kind: { type: "paragraph" },
  },
  {
    id: "h1",
    title: "Heading 1",
    description: "Large script section heading",
    category: "Basic",
    icon: "pencil",
    keywords: ["h1", "heading", "title", "section"],
    shortcut: "#",
    kind: { type: "heading", level: 1, collapsed: false },
  },
  {
    id: "h2",
    title: "Heading 2",
    description: "Medium section heading",
    category: "Basic",
    icon: "pencil",
    keywords: ["h2", "heading", "subtitle"],
    shortcut: "##",
    kind: { type: "heading", level: 2, collapsed: false },
  },
  {
    id: "h3",
    title: "Heading 3",
    description: "Small subsection heading",
    category: "Basic",
    icon: "pencil",
    keywords: ["h3", "heading", "subheading"],
    shortcut: "###",
    kind: { type: "heading", level: 3, collapsed: false },
  },
  {
    id: "h4",
    title: "Heading 4",
    description: "Compact heading level 4",
    category: "Basic",
    icon: "pencil",
    keywords: ["h4", "heading"],
    shortcut: "####",
    kind: { type: "heading", level: 4, collapsed: false },
  },
  {
    id: "h5",
    title: "Heading 5",
    description: "Compact heading level 5",
    category: "Basic",
    icon: "pencil",
    keywords: ["h5", "heading"],
    shortcut: "#####",
    kind: { type: "heading", level: 5, collapsed: false },
  },
  {
    id: "h6",
    title: "Heading 6",
    description: "Compact heading level 6",
    category: "Basic",
    icon: "pencil",
    keywords: ["h6", "heading"],
    shortcut: "######",
    kind: { type: "heading", level: 6, collapsed: false },
  },
  {
    id: "quote",
    title: "Quote",
    description: "Felt-tip margin quotation block",
    category: "Basic",
    icon: "message-square",
    keywords: ["quote", "blockquote", "citation"],
    shortcut: ">",
    kind: { type: "quote" },
  },
  {
    id: "callout",
    title: "Callout",
    description: "Highlighted stationery callout box",
    category: "Basic",
    icon: "lightbulb",
    keywords: ["callout", "note", "tip", "warning", "info", "box"],
    kind: { type: "callout", icon: "lightbulb", tone: "yellow" },
  },
  {
    id: "divider",
    title: "Divider",
    description: "Hand-drawn horizontal ink rule",
    category: "Basic",
    icon: "minus",
    keywords: ["divider", "hr", "line", "separator", "rule"],
    shortcut: "---",
    kind: { type: "divider" },
  },
  {
    id: "note-container",
    title: "Note Container",
    description: "Tactile paper card section",
    category: "Basic",
    icon: "book-open",
    keywords: ["note", "container", "card", "section", "paper"],
    kind: { type: "noteContainer", title: "Note Section", paperStock: "card", showInPage: true },
  },

  // Lists
  {
    id: "bulleted",
    title: "Bulleted List",
    description: "Simple nested bullet list",
    category: "Lists",
    icon: "list",
    keywords: ["bullet", "list", "ul", "unordered"],
    shortcut: "-",
    kind: { type: "bulletedList", collapsed: false },
  },
  {
    id: "numbered",
    title: "Numbered List",
    description: "Auto-numbered ordered list",
    category: "Lists",
    icon: "list-filter",
    keywords: ["number", "ordered", "list", "ol"],
    shortcut: "1.",
    kind: { type: "numberedList", collapsed: false },
  },
  {
    id: "todo",
    title: "To-do List",
    description: "Hand-drawn Looseleaf checkbox item",
    category: "Lists",
    icon: "square-check",
    keywords: ["todo", "task", "checkbox", "check"],
    shortcut: "[]",
    kind: { type: "todoList", checked: false, collapsed: false },
  },

  // Code & Math
  {
    id: "code",
    title: "Code Block",
    description: "Syntax-highlighted code slip",
    category: "Code & Math",
    icon: "code",
    keywords: ["code", "snippet", "typescript", "rust", "python"],
    shortcut: "```",
    kind: {
      type: "code",
      language: "typescript",
      caption: "",
      lineNumbers: true,
      wrap: false,
      previewMode: "code",
    },
  },
  {
    id: "mermaid",
    title: "Mermaid Diagram",
    description: "Flowchart / sequence diagram with live preview",
    category: "Code & Math",
    icon: "git-branch",
    keywords: ["mermaid", "diagram", "flowchart", "chart", "graph"],
    kind: {
      type: "code",
      language: "mermaid",
      caption: "Mermaid Diagram",
      lineNumbers: true,
      wrap: false,
      previewMode: "split",
    },
  },
  {
    id: "svg-preview",
    title: "SVG Preview Block",
    description: "Editable SVG markup with live preview",
    category: "Code & Math",
    icon: "file-code",
    keywords: ["svg", "vector", "graphic", "preview"],
    kind: {
      type: "code",
      language: "svg",
      caption: "SVG Sketch",
      lineNumbers: true,
      wrap: false,
      previewMode: "split",
    },
  },
  {
    id: "latex",
    title: "LaTeX Equation",
    description: "Display math rendered with KaTeX",
    category: "Code & Math",
    icon: "calculator",
    keywords: ["latex", "math", "equation", "formula", "katex"],
    shortcut: "$$",
    kind: { type: "latex", equation: "E = mc^2" },
  },

  // Media
  {
    id: "image",
    title: "Image",
    description: "Upload or paste local image blob",
    category: "Media",
    icon: "image",
    keywords: ["image", "photo", "picture", "upload", "polaroid"],
    kind: {
      type: "image",
      blobHash: "",
      caption: "",
      width: null,
      height: null,
      rotation: 0,
    },
  },
  {
    id: "attachment",
    title: "Attachment",
    description: "Attach any local file to disk",
    category: "Media",
    icon: "paperclip",
    keywords: ["attachment", "file", "upload", "pdf", "blob"],
    kind: {
      type: "attachment",
      blobHash: "",
      filename: "",
      mime: "application/octet-stream",
      sizeBytes: 0,
    },
  },
  {
    id: "bookmark",
    title: "Bookmark Card",
    description: "Tactile Looseleaf link card",
    category: "Media",
    icon: "bookmark",
    keywords: ["bookmark", "link", "url", "web", "card"],
    kind: {
      type: "bookmark",
      url: "",
      title: "",
      description: "",
      iconUrl: null,
    },
  },

  // Database
  {
    id: "simple-table",
    title: "Simple Table",
    description: "Editable rows, columns & alignments",
    category: "Database",
    icon: "layout-grid",
    keywords: ["table", "grid", "simple", "cells"],
    kind: {
      type: "simpleTable",
      headers: true,
      rows: [
        [[{ text: "Column 1", marks: {} }], [{ text: "Column 2", marks: {} }], [{ text: "Column 3", marks: {} }]],
        [[{ text: "", marks: {} }], [{ text: "", marks: {} }], [{ text: "", marks: {} }]],
      ],
      alignments: ["left", "left", "left"],
    },
  },
  {
    id: "database-table",
    title: "Database — Table View",
    description: "Multi-view structured inline database",
    category: "Database",
    icon: "table",
    keywords: ["database", "table", "db", "tracker", "records"],
    action: "insert-database-table",
  },
  {
    id: "database-kanban",
    title: "Database — Kanban Board",
    description: "Sticky-note Kanban columns database",
    category: "Database",
    icon: "layout-dashboard",
    keywords: ["kanban", "board", "database", "columns", "sprint"],
    action: "insert-database-kanban",
  },
  {
    id: "database-calendar",
    title: "Database — Calendar",
    description: "Monthly calendar database view",
    category: "Database",
    icon: "calendar-days",
    keywords: ["calendar", "schedule", "database", "dates"],
    action: "insert-database-calendar",
  },

  // Embeds
  {
    id: "embed-doc",
    title: "Embed Document",
    description: "Live preview card of another doc",
    category: "Embeds",
    icon: "file-plus",
    keywords: ["embed", "doc", "page", "synced", "transclude"],
    kind: { type: "embedDoc", targetDocId: "", style: "card" },
  },
  {
    id: "surface-ref",
    title: "Surface Portal (Edgeless)",
    description: "Live portal to an Edgeless Frame or Group",
    category: "Embeds",
    icon: "frame",
    keywords: ["surface", "portal", "edgeless", "frame", "whiteboard", "canvas"],
    kind: { type: "surfaceRef", targetElementId: "", caption: "Surface Portal" },
  },
  {
    id: "embed-web",
    title: "Web Embed",
    description: "YouTube, Figma, GitHub or URL card",
    category: "Embeds",
    icon: "globe",
    keywords: ["web", "youtube", "figma", "github", "iframe", "embed"],
    kind: { type: "embedWeb", url: "", provider: "generic", title: "" },
  },

  // Date & Actions
  {
    id: "ai-copilot",
    title: "Ask Looseleaf AI",
    description: "Open local Copilot for citation RAG & undoable actions",
    category: "Date & Actions",
    icon: "sparkles",
    keywords: ["ai", "copilot", "rag", "ask", "agent", "summarize", "local"],
    shortcut: "⌘J",
    action: "open-ai-copilot",
  },
  {
    id: "date-today",
    title: "Today's Date",
    description: "Insert today's ISO date chip",
    category: "Date & Actions",
    icon: "calendar-check",
    keywords: ["today", "date", "now", "day"],
    action: "insert-date-today",
  },
  {
    id: "date-tomorrow",
    title: "Tomorrow",
    description: "Insert tomorrow's date chip",
    category: "Date & Actions",
    icon: "calendar-plus",
    keywords: ["tomorrow", "date", "next"],
    action: "insert-date-tomorrow",
  },
  {
    id: "date-yesterday",
    title: "Yesterday",
    description: "Insert yesterday's date chip",
    category: "Date & Actions",
    icon: "calendar",
    keywords: ["yesterday", "date", "prev"],
    action: "insert-date-yesterday",
  },
  {
    id: "new-linked-doc",
    title: "New Linked Document",
    description: "Create & link a fresh document",
    category: "Date & Actions",
    icon: "link",
    keywords: ["new", "linked", "doc", "create", "page"],
    action: "create-linked-doc",
  },
  {
    id: "split-note",
    title: "Split Note Here (Note Slicer)",
    description: "Slice following blocks into a Note Card",
    category: "Date & Actions",
    icon: "arrow-down",
    keywords: ["split", "slicer", "note", "card"],
    action: "split-note",
  },
  {
    id: "duplicate-block",
    title: "Duplicate Block",
    description: "Clone this block right below",
    category: "Date & Actions",
    icon: "copy",
    keywords: ["duplicate", "clone", "copy"],
    action: "duplicate-block",
  },
  {
    id: "delete-block",
    title: "Delete Block",
    description: "Remove this block from page",
    category: "Date & Actions",
    icon: "trash",
    keywords: ["delete", "remove", "trash"],
    action: "delete-block",
  },
]

function fuzzyScore(item: SlashCommandItem, q: string): number {
  if (!q) return 1
  const lower = q.toLowerCase()
  const title = item.title.toLowerCase()
  if (title === lower) return 100
  if (title.startsWith(lower)) return 80
  if (title.includes(lower)) return 60
  if (item.keywords.some((k) => k.startsWith(lower))) return 50
  if (item.keywords.some((k) => k.includes(lower))) return 40
  if (item.description.toLowerCase().includes(lower)) return 25
  // Subsequence fuzzy match
  let qi = 0
  for (let i = 0; i < title.length && qi < lower.length; i++) {
    if (title[i] === lower[qi]) qi++
  }
  return qi === lower.length ? 15 : 0
}

export interface SlashMenuProps {
  query: string
  rect: { top: number; left: number }
  onSelect: (item: SlashCommandItem) => void
  onClose: () => void
}

export function SlashMenu({ query, rect, onSelect, onClose }: SlashMenuProps) {
  const [activeCategory, setActiveCategory] = React.useState<SlashCategory>("All")
  const [selectedIndex, setSelectedIndex] = React.useState(0)
  const listRef = React.useRef<HTMLDivElement | null>(null)

  const filtered = React.useMemo(() => {
    const q = query.trim()
    const base =
      q.length > 0 || activeCategory === "All"
        ? SLASH_COMMANDS
        : SLASH_COMMANDS.filter((item) => item.category === activeCategory)
    if (!q) return [...base]
    return base
      .map((item) => ({ item, score: fuzzyScore(item, q) }))
      .filter((x) => x.score > 0)
      .sort((a, b) => b.score - a.score)
      .map((x) => x.item)
  }, [activeCategory, query])

  React.useEffect(() => {
    setSelectedIndex(0)
  }, [query, activeCategory])

  React.useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        e.preventDefault()
        e.stopPropagation()
        onClose()
        return
      }
      if (e.key === "ArrowDown") {
        e.preventDefault()
        e.stopPropagation()
        setSelectedIndex((prev) => (filtered.length ? (prev + 1) % filtered.length : 0))
        return
      }
      if (e.key === "ArrowUp") {
        e.preventDefault()
        e.stopPropagation()
        setSelectedIndex((prev) =>
          filtered.length ? (prev - 1 + filtered.length) % filtered.length : 0,
        )
        return
      }
      if (e.key === "Enter") {
        e.preventDefault()
        e.stopPropagation()
        const picked = filtered[selectedIndex]
        if (picked) onSelect(picked)
      }
    }
    window.addEventListener("keydown", onKeyDown, true)
    return () => window.removeEventListener("keydown", onKeyDown, true)
  }, [filtered, onClose, onSelect, selectedIndex])

  // Keep menu inside viewport bounds
  const posStyle = React.useMemo<React.CSSProperties>(() => {
    const menuW = 460
    const menuH = 340
    const vw = typeof window !== "undefined" ? window.innerWidth : 1200
    const vh = typeof window !== "undefined" ? window.innerHeight : 800
    const left = Math.max(12, Math.min(rect.left, vw - menuW - 12))
    const fitsBelow = rect.top + menuH < vh - 16
    const top = fitsBelow ? rect.top : Math.max(12, rect.top - menuH - 28)
    return { top, left }
  }, [rect])

  return (
    <div
      data-testid="slash-menu"
      role="listbox"
      aria-label="Slash commands"
      style={posStyle}
      className="fixed z-(--ll-z-popover) w-[min(460px,calc(100vw-24px))]"
      onMouseDown={(e) => {
        // Prevent losing caret focus unnecessarily while clicking categories/items
        e.preventDefault()
      }}
    >
      <Paper stock="slip" tilt={false} className="overflow-hidden border border-pencil-mark/60 p-0">
        <div className="flex items-center justify-between border-b border-line-soft px-3 py-1.5 text-xs text-ink-muted">
          <span className="flex items-center gap-1.5 font-type">
            <Icon name="slash" size={12} />
            Insert block {query ? `— "${query}"` : ""}
          </span>
          <span className="font-mono text-[11px]">↑↓ · Enter · Esc</span>
        </div>

        <div className="grid grid-cols-[136px_1fr] max-sm:grid-cols-1">
          {/* Left Category Pane */}
          <div className="flex flex-col gap-0.5 border-e border-line-soft bg-paper-shade/40 p-1.5 max-sm:flex-row max-sm:overflow-x-auto max-sm:border-e-0 max-sm:border-b">
            {CATEGORIES.map((cat) => {
              const active = activeCategory === cat.id && !query.trim()
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => setActiveCategory(cat.id)}
                  className={cn(
                    "flex items-center gap-2 rounded-xs px-2 py-1.5 text-start text-sm font-hand transition-colors shrink-0",
                    active
                      ? "bg-hi/60 font-bold text-ink"
                      : "text-ink-soft hover:bg-hi/25 hover:text-ink",
                  )}
                >
                  <Icon name={cat.icon} size={14} className="text-ink-muted" />
                  <span className="truncate">{cat.label}</span>
                </button>
              )
            })}
          </div>

          {/* Right Filtered Items Pane */}
          <div ref={listRef} className="max-h-[280px] overflow-y-auto p-1.5">
            {filtered.length === 0 ? (
              <div className="px-3 py-8 text-center text-sm text-ink-muted">
                No commands match &ldquo;{query}&rdquo;
              </div>
            ) : (
              filtered.map((item, idx) => {
                const isSelected = idx === selectedIndex
                return (
                  <button
                    key={item.id}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    data-testid={`slash-item-${item.id}`}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => onSelect(item)}
                    className={cn(
                      "flex w-full items-center gap-2.5 rounded-xs px-2.5 py-1.5 text-start transition-colors",
                      isSelected ? "bg-hi/65 text-ink" : "text-ink hover:bg-hi/30",
                    )}
                  >
                    <span className="flex size-7 shrink-0 items-center justify-center rounded-xs border border-pencil-mark/40 bg-paper text-ink">
                      <Icon name={item.icon} size={15} />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate font-hand text-[15px] leading-tight font-bold">
                        {item.title}
                      </span>
                      <span className="block truncate text-xs text-ink-muted">
                        {item.description}
                      </span>
                    </span>
                    {item.shortcut ? (
                      <span className="shrink-0 rounded-xs border border-pencil-mark/50 bg-paper-shade/70 px-1.5 py-0.5 font-mono text-[11px] text-ink-muted">
                        {item.shortcut}
                      </span>
                    ) : null}
                  </button>
                )
              })
            )}
          </div>
        </div>
      </Paper>
    </div>
  )
}
