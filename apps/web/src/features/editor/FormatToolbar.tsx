import * as React from "react"
import { Paper } from "@/components/ui/paper"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import type { BlockKind, TextMarks } from "@/api/types"
import type { IconName } from "@/lib/ink/art/icons"
import { cn } from "@/lib/utils"
import type { TextSelectionState } from "./types"

const TEXT_COLORS = [
  { label: "Default", value: "" },
  { label: "Ink Blue", value: "#2c4f9e" },
  { label: "Marker Red", value: "#c2412d" },
  { label: "Forest Green", value: "#3b7a4b" },
  { label: "Burnt Orange", value: "#df6b3c" },
  { label: "Grape", value: "#8f6fd6" },
  { label: "Pencil", value: "#6b6660" },
] as const

const HIGHLIGHT_SWATCHES = [
  { label: "Yellow", value: "yellow", bg: "bg-hi" },
  { label: "Pink", value: "pink", bg: "bg-sticky-pink" },
  { label: "Green", value: "green", bg: "bg-sticky-green" },
  { label: "Blue", value: "blue", bg: "bg-sticky-blue" },
  { label: "Clear", value: "", bg: "bg-paper border border-dashed border-pencil-mark" },
] as const

const TURN_INTO_OPTIONS: readonly { label: string; icon: IconName; kind: BlockKind }[] = [
  { label: "Paragraph", icon: "file-text", kind: { type: "paragraph" } },
  { label: "Heading 1", icon: "pencil", kind: { type: "heading", level: 1, collapsed: false } },
  { label: "Heading 2", icon: "pencil", kind: { type: "heading", level: 2, collapsed: false } },
  { label: "Heading 3", icon: "pencil", kind: { type: "heading", level: 3, collapsed: false } },
  { label: "Bulleted List", icon: "list", kind: { type: "bulletedList", collapsed: false } },
  { label: "Numbered List", icon: "list-filter", kind: { type: "numberedList", collapsed: false } },
  { label: "To-do List", icon: "square-check", kind: { type: "todoList", checked: false, collapsed: false } },
  { label: "Quote", icon: "message-square", kind: { type: "quote" } },
  { label: "Callout", icon: "lightbulb", kind: { type: "callout", icon: "lightbulb", tone: "yellow" } },
  {
    label: "Code Block",
    icon: "code",
    kind: {
      type: "code",
      language: "typescript",
      caption: "",
      lineNumbers: true,
      wrap: false,
      previewMode: "code",
    },
  },
]

export interface FormatToolbarProps {
  selection: TextSelectionState
  initialMode?: "default" | "link" | "comment"
  onToggleMark: (mark: "bold" | "italic" | "underline" | "strike" | "code") => void
  onApplyMarkPatch: (patch: Partial<TextMarks>) => void
  onTurnInto: (kind: BlockKind) => void
  onAddComment: (body: string) => Promise<void>
  onClose: () => void
}

export function FormatToolbar({
  selection,
  initialMode = "default",
  onToggleMark,
  onApplyMarkPatch,
  onTurnInto,
  onAddComment,
  onClose,
}: FormatToolbarProps) {
  const [subPanel, setSubPanel] = React.useState<
    "none" | "color" | "highlight" | "link" | "comment" | "turnInto"
  >(initialMode === "link" ? "link" : initialMode === "comment" ? "comment" : "none")

  const [linkUrl, setLinkUrl] = React.useState(selection.activeMarks.link ?? "")
  const [commentBody, setCommentBody] = React.useState("")
  const [submittingComment, setSubmittingComment] = React.useState(false)

  React.useEffect(() => {
    setLinkUrl(selection.activeMarks.link ?? "")
  }, [selection.activeMarks.link])

  React.useEffect(() => {
    if (initialMode === "link") setSubPanel("link")
    else if (initialMode === "comment") setSubPanel("comment")
  }, [initialMode])

  const posStyle = React.useMemo<React.CSSProperties>(() => {
    const toolbarW = 440
    const vw = typeof window !== "undefined" ? window.innerWidth : 1200
    const centerLeft = selection.rect.left + selection.rect.width / 2 - toolbarW / 2
    const left = Math.max(12, Math.min(centerLeft, vw - toolbarW - 12))
    const top = Math.max(12, selection.rect.top - 48)
    return { top, left }
  }, [selection.rect])

  const m = selection.activeMarks

  const handleApplyLink = (e: React.FormEvent) => {
    e.preventDefault()
    const trimmed = linkUrl.trim()
    onApplyMarkPatch({ link: trimmed || undefined })
    setSubPanel("none")
  }

  const handleSubmitComment = async (e: React.FormEvent) => {
    e.preventDefault()
    const trimmed = commentBody.trim()
    if (!trimmed) return
    setSubmittingComment(true)
    try {
      await onAddComment(trimmed)
      setCommentBody("")
      setSubPanel("none")
      onClose()
    } finally {
      setSubmittingComment(false)
    }
  }

  return (
    <div
      data-testid="format-toolbar"
      role="toolbar"
      aria-label="Text formatting"
      style={posStyle}
      className="fixed z-(--ll-z-popover) flex flex-col gap-1.5"
      onMouseDown={(e) => {
        const tag = (e.target as HTMLElement)?.tagName
        if (tag !== "INPUT" && tag !== "TEXTAREA") {
          e.preventDefault()
        }
      }}
    >
      <Paper
        stock="slip"
        tilt={false}
        className="flex flex-wrap items-center gap-0.5 border border-pencil-mark/65 px-1.5 py-1"
      >
        {/* Turn Into */}
        <button
          type="button"
          title="Turn block into..."
          onClick={() => setSubPanel((p) => (p === "turnInto" ? "none" : "turnInto"))}
          className={cn(
            "flex h-7 items-center gap-1 rounded-xs px-2 text-xs font-hand font-bold text-ink hover:bg-hi/40",
            subPanel === "turnInto" && "bg-hi/60",
          )}
        >
          <span>Turn into</span>
          <Icon name="chevron-down" size={12} />
        </button>

        <span className="mx-0.5 h-4 w-px bg-line-soft" />

        <button
          type="button"
          title="Bold (Ctrl/Cmd+B)"
          aria-pressed={Boolean(m.bold)}
          data-testid="format-bold"
          onClick={() => onToggleMark("bold")}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            m.bold && "bg-hi/75 font-bold",
          )}
        >
          <Icon name="bold" size={14} />
        </button>

        <button
          type="button"
          title="Italic (Ctrl/Cmd+I)"
          aria-pressed={Boolean(m.italic)}
          data-testid="format-italic"
          onClick={() => onToggleMark("italic")}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            m.italic && "bg-hi/75",
          )}
        >
          <Icon name="italic" size={14} />
        </button>

        <button
          type="button"
          title="Underline (Ctrl/Cmd+U)"
          aria-pressed={Boolean(m.underline)}
          data-testid="format-underline"
          onClick={() => onToggleMark("underline")}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            m.underline && "bg-hi/75",
          )}
        >
          <Icon name="underline" size={14} />
        </button>

        <button
          type="button"
          title="Strikethrough (Ctrl/Cmd+Shift+S)"
          aria-pressed={Boolean(m.strike)}
          data-testid="format-strike"
          onClick={() => onToggleMark("strike")}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            m.strike && "bg-hi/75",
          )}
        >
          <Icon name="slash" size={14} />
        </button>

        <button
          type="button"
          title="Inline Code (Ctrl/Cmd+E)"
          aria-pressed={Boolean(m.code)}
          data-testid="format-code"
          onClick={() => onToggleMark("code")}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            m.code && "bg-hi/75",
          )}
        >
          <Icon name="code" size={14} />
        </button>

        <span className="mx-0.5 h-4 w-px bg-line-soft" />

        {/* Text Color */}
        <button
          type="button"
          title="Text Color"
          onClick={() => setSubPanel((p) => (p === "color" ? "none" : "color"))}
          className={cn(
            "flex h-7 items-center gap-0.5 rounded-xs px-1.5 font-hand text-sm font-bold hover:bg-hi/40",
            subPanel === "color" && "bg-hi/60",
          )}
          style={{ color: m.color || undefined }}
        >
          <span>A</span>
          <Icon name="chevron-down" size={10} />
        </button>

        {/* Looseleaf Highlighter */}
        <button
          type="button"
          title="Looseleaf Highlighter"
          data-testid="format-highlight"
          onClick={() => setSubPanel((p) => (p === "highlight" ? "none" : "highlight"))}
          className={cn(
            "flex h-7 items-center gap-1 rounded-xs px-1.5 text-ink hover:bg-hi/40",
            (m.highlight || subPanel === "highlight") && "bg-hi/70",
          )}
        >
          <Icon name="pencil" size={13} />
          <span className="size-2.5 rounded-full border border-ink/40 bg-hi" />
        </button>

        {/* Link */}
        <button
          type="button"
          title="Link (Ctrl/Cmd+K)"
          data-testid="format-link"
          onClick={() => setSubPanel((p) => (p === "link" ? "none" : "link"))}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            (m.link || subPanel === "link") && "bg-hi/75 text-ink-you",
          )}
        >
          <Icon name="link" size={14} />
        </button>

        {/* Inline LaTeX */}
        <button
          type="button"
          title="Inline LaTeX Equation"
          data-testid="format-latex"
          onClick={() => {
            if (m.inlineLatex) {
              onApplyMarkPatch({ inlineLatex: undefined })
            } else {
              onApplyMarkPatch({ inlineLatex: selection.selectedText.trim() })
            }
          }}
          className={cn(
            "flex size-7 items-center justify-center rounded-xs text-ink hover:bg-hi/40",
            m.inlineLatex && "bg-hi/75",
          )}
        >
          <Icon name="calculator" size={14} />
        </button>

        <span className="mx-0.5 h-4 w-px bg-line-soft" />

        {/* Add Comment */}
        <button
          type="button"
          title="Add Local Comment"
          data-testid="format-comment"
          onClick={() => setSubPanel((p) => (p === "comment" ? "none" : "comment"))}
          className={cn(
            "flex h-7 items-center gap-1 rounded-xs px-2 text-xs font-hand font-bold text-ink hover:bg-hi/40",
            subPanel === "comment" && "bg-hi/70",
          )}
        >
          <Icon name="message-square" size={13} />
          <span>Comment</span>
        </button>
      </Paper>

      {/* Sub-panels */}
      {subPanel === "color" && (
        <Paper stock="slip" tilt={false} className="flex items-center gap-1.5 border border-pencil-mark/60 p-2">
          <span className="text-xs font-type text-ink-muted">Ink:</span>
          {TEXT_COLORS.map((c) => (
            <button
              key={c.label}
              type="button"
              title={c.label}
              onClick={() => {
                onApplyMarkPatch({ color: c.value || undefined })
                setSubPanel("none")
              }}
              className={cn(
                "flex size-6 items-center justify-center rounded-xs border border-pencil-mark/50 font-hand text-xs font-bold hover:scale-105",
                m.color === c.value && "ring-2 ring-focus",
              )}
              style={{ color: c.value || "var(--ll-ink)" }}
            >
              A
            </button>
          ))}
        </Paper>
      )}

      {subPanel === "highlight" && (
        <Paper stock="slip" tilt={false} className="flex items-center gap-1.5 border border-pencil-mark/60 p-2">
          <span className="text-xs font-type text-ink-muted">Marker:</span>
          {HIGHLIGHT_SWATCHES.map((sw) => (
            <button
              key={sw.label}
              type="button"
              title={`Highlight ${sw.label}`}
              onClick={() => {
                onApplyMarkPatch({ highlight: sw.value || undefined })
                setSubPanel("none")
              }}
              className={cn(
                "size-6 rounded-xs border border-ink/30 transition-transform hover:scale-110",
                sw.bg,
                m.highlight === sw.value && "ring-2 ring-focus",
              )}
            />
          ))}
        </Paper>
      )}

      {subPanel === "link" && (
        <Paper stock="slip" tilt={false} className="border border-pencil-mark/60 p-2">
          <form onSubmit={handleApplyLink} className="flex items-center gap-1.5">
            <input
              type="url"
              autoFocus
              value={linkUrl}
              onChange={(e) => setLinkUrl(e.target.value)}
              placeholder="https://example.com"
              className="h-7 min-w-[220px] flex-1 rounded-xs border border-pencil-mark bg-paper px-2 font-mono text-xs text-ink outline-none focus:border-focus"
            />
            <Button type="submit" size="xs" variant="default">
              <Icon name="check" size={12} />
              Apply
            </Button>
            {m.link ? (
              <Button
                type="button"
                size="xs"
                variant="ghost"
                onClick={() => {
                  onApplyMarkPatch({ link: undefined })
                  setLinkUrl("")
                  setSubPanel("none")
                }}
              >
                <Icon name="x" size={12} />
              </Button>
            ) : null}
          </form>
        </Paper>
      )}

      {subPanel === "comment" && (
        <Paper stock="slip" tilt={false} className="w-[320px] border border-pencil-mark/60 p-2.5">
          <form onSubmit={handleSubmitComment} className="flex flex-col gap-2">
            <div className="truncate border-s-2 border-hi-deep ps-2 text-xs italic text-ink-muted">
              &ldquo;{selection.selectedText}&rdquo;
            </div>
            <textarea
              autoFocus
              rows={2}
              value={commentBody}
              onChange={(e) => setCommentBody(e.target.value)}
              placeholder="Write a margin note..."
              className="w-full rounded-xs border border-pencil-mark bg-paper p-2 font-hand text-sm text-ink outline-none focus:border-focus"
            />
            <div className="flex justify-end gap-1.5">
              <Button
                type="button"
                size="xs"
                variant="ghost"
                onClick={() => setSubPanel("none")}
              >
                Cancel
              </Button>
              <Button
                type="submit"
                size="xs"
                disabled={submittingComment || !commentBody.trim()}
              >
                Post Note
              </Button>
            </div>
          </form>
        </Paper>
      )}

      {subPanel === "turnInto" && (
        <Paper
          stock="slip"
          tilt={false}
          className="grid w-[230px] grid-cols-1 gap-0.5 border border-pencil-mark/60 p-1.5"
        >
          {TURN_INTO_OPTIONS.map((opt) => (
            <button
              key={opt.label}
              type="button"
              onClick={() => {
                onTurnInto(opt.kind)
                setSubPanel("none")
                onClose()
              }}
              className="flex items-center gap-2 rounded-xs px-2 py-1 text-start text-sm font-hand text-ink hover:bg-hi/50"
            >
              <Icon name={opt.icon} size={14} className="text-ink-muted" />
              <span>{opt.label}</span>
            </button>
          ))}
        </Paper>
      )}
    </div>
  )
}

export interface MobileFormatToolbarProps {
  canUndo: boolean
  canRedo: boolean
  onBold: () => void
  onItalic: () => void
  onHighlight: () => void
  onToggleTodo: () => void
  onCycleHeading: () => void
  onOpenSlash: () => void
  onIndent: () => void
  onOutdent: () => void
  onUndo: () => void
  onRedo: () => void
}

export function MobileFormatToolbar({
  canUndo,
  canRedo,
  onBold,
  onItalic,
  onHighlight,
  onToggleTodo,
  onCycleHeading,
  onOpenSlash,
  onIndent,
  onOutdent,
  onUndo,
  onRedo,
}: MobileFormatToolbarProps) {
  return (
    <div
      data-testid="mobile-format-toolbar"
      role="toolbar"
      aria-label="Mobile formatting toolbar"
      className="sticky bottom-0 z-(--ll-z-sticky) mt-4 border-t border-pencil-mark/60 bg-slip/95 px-2 py-1.5 backdrop-blur-xs md:hidden"
      onMouseDown={(e) => e.preventDefault()}
    >
      <div className="flex items-center gap-1 overflow-x-auto [scrollbar-width:none]">
        <Button type="button" size="icon-sm" variant="ghost" aria-label="Bold" onClick={onBold}>
          <Icon name="bold" size={16} />
        </Button>
        <Button type="button" size="icon-sm" variant="ghost" aria-label="Italic" onClick={onItalic}>
          <Icon name="italic" size={16} />
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label="Highlight"
          onClick={onHighlight}
        >
          <Icon name="pencil" size={16} />
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label="To-do list"
          onClick={onToggleTodo}
        >
          <Icon name="square-check" size={16} />
        </Button>
        <Button
          type="button"
          size="xs"
          variant="ghost"
          aria-label="Toggle heading"
          onClick={onCycleHeading}
          className="font-script text-base"
        >
          H
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="secondary"
          aria-label="Slash menu"
          onClick={onOpenSlash}
        >
          <Icon name="slash" size={15} />
        </Button>
        <span className="mx-0.5 h-4 w-px shrink-0 bg-line-soft" />
        <Button type="button" size="icon-sm" variant="ghost" aria-label="Indent" onClick={onIndent}>
          <Icon name="chevrons-right" size={15} />
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label="Outdent"
          onClick={onOutdent}
        >
          <Icon name="chevrons-left" size={15} />
        </Button>
        <span className="mx-0.5 h-4 w-px shrink-0 bg-line-soft" />
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label="Undo"
          disabled={!canUndo}
          onClick={onUndo}
        >
          <Icon name="undo-2" size={15} />
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label="Redo"
          disabled={!canRedo}
          onClick={onRedo}
        >
          <Icon name="redo-2" size={15} />
        </Button>
      </div>
    </div>
  )
}
