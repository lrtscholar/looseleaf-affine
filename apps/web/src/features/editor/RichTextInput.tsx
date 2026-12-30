import * as React from "react"
import katex from "katex"
import type {
  BlockId,
  BlockKind,
  DocMode,
  DocSummary,
  RichTextSpan,
  TextMarks,
} from "@/api/types"
import { cn } from "@/lib/utils"
import {
  applyInlineMarkdownShortcuts,
  applyPlainTextDiff,
  detectBlockMarkdownShortcut,
  getActiveMarksInRange,
  replaceTextRange,
  spansToPlainText,
  splitSpansAtOffset,
  toggleBooleanMarkInRange,
} from "./rich-text"
import type { MentionTriggerState, SlashTriggerState, TextSelectionState } from "./types"

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;")
}

const HIGHLIGHT_STYLES: Record<string, string> = {
  yellow: "background-color: color-mix(in srgb, var(--ll-hi) 68%, transparent);",
  pink: "background-color: color-mix(in srgb, var(--ll-sticky-pink) 78%, transparent);",
  green: "background-color: color-mix(in srgb, var(--ll-sticky-green) 78%, transparent);",
  blue: "background-color: color-mix(in srgb, var(--ll-sticky-blue) 78%, transparent);",
}

function resolveHighlightCss(val: string): string {
  if (HIGHLIGHT_STYLES[val]) return HIGHLIGHT_STYLES[val]
  return `background-color: ${escapeHtml(val)};`
}

function renderLatexInline(equation: string): string {
  try {
    return katex.renderToString(equation, {
      displayMode: false,
      throwOnError: false,
      strict: false,
    })
  } catch {
    return `<code>$${escapeHtml(equation)}$</code>`
  }
}

interface HighlightRange {
  start: number
  end: number
  isActive: boolean
}

function renderPlainSegmentWithFinds(
  text: string,
  baseOffset: number,
  highlights: HighlightRange[],
  allDocsByTitleLower: Map<string, DocSummary>,
  allowWikiLinks: boolean,
): string {
  if (!text) return ""

  // If find highlights overlap this segment, split by them first
  const overlapping = highlights.filter(
    (h) => h.end > baseOffset && h.start < baseOffset + text.length,
  )
  if (overlapping.length > 0) {
    let cursor = 0
    let html = ""
    for (const h of overlapping) {
      const s = Math.max(0, h.start - baseOffset)
      const e = Math.min(text.length, h.end - baseOffset)
      if (s > cursor) {
        html += escapeHtml(text.slice(cursor, s))
      }
      if (e > s) {
        const cls = h.isActive
          ? "bg-marker text-paper rounded-xs px-0.5 font-bold"
          : "bg-hi/80 text-ink rounded-xs px-0.5"
        html += `<mark data-find-match="${h.isActive ? "active" : "match"}" class="${cls}">${escapeHtml(text.slice(s, e))}</mark>`
      }
      cursor = Math.max(cursor, e)
    }
    if (cursor < text.length) {
      html += escapeHtml(text.slice(cursor))
    }
    return html
  }

  // Detect seeded wiki-links [[Doc Title]] inside plain spans so they are clickable too
  if (allowWikiLinks && text.includes("[[")) {
    const wikiRe = /\[\[([^\]]+)\]\]/g
    let last = 0
    let out = ""
    let match: RegExpExecArray | null
    while ((match = wikiRe.exec(text)) !== null) {
      const title = match[1].trim()
      const found = allDocsByTitleLower.get(title.toLowerCase())
      if (match.index > last) {
        out += escapeHtml(text.slice(last, match.index))
      }
      if (found) {
        out += `<span data-doc-ref="${escapeHtml(found.id)}" data-raw-text="${escapeHtml(match[0])}" contenteditable="false" title="Click to open · Ctrl/Cmd+Click new tab · Alt+Click peek" class="inline-flex items-center gap-1 mx-0.5 px-1.5 py-0.5 rounded-sm bg-paper-shade/90 border border-pencil-mark/60 text-ink-you font-bold text-[0.92em] cursor-pointer hover:bg-hi/40 transition-colors align-baseline select-none">📄 ${escapeHtml(found.title)}</span>`
      } else {
        out += escapeHtml(match[0])
      }
      last = match.index + match[0].length
    }
    if (last < text.length) {
      out += escapeHtml(text.slice(last))
    }
    return out
  }

  return escapeHtml(text)
}

function renderSpansToHtml(
  spans: RichTextSpan[],
  allDocs: DocSummary[],
  findRanges: HighlightRange[],
): string {
  if (!spans || spans.length === 0) return ""
  const docsById = new Map<string, DocSummary>()
  const docsByTitleLower = new Map<string, DocSummary>()
  for (const d of allDocs) {
    docsById.set(d.id, d)
    if (!d.trashed) {
      docsByTitleLower.set(d.title.trim().toLowerCase(), d)
    }
  }

  let offset = 0
  let html = ""

  for (const span of spans) {
    const text = span.text
    const m: TextMarks = span.marks ?? {}
    const spanStart = offset
    offset += text.length

    // Atomic Doc Reference chip
    if (m.docRef) {
      const target = docsById.get(m.docRef)
      const label = target?.title || text.replace(/^@/, "") || "Linked Doc"
      html += `<span data-doc-ref="${escapeHtml(m.docRef)}" data-raw-text="${escapeHtml(text)}" contenteditable="false" title="Click to open · Ctrl/Cmd+Click new tab · Alt+Click peek" class="inline-flex items-center gap-1 mx-0.5 px-1.5 py-0.5 rounded-sm bg-paper-shade/90 border border-pencil-mark/60 text-ink-you font-bold text-[0.92em] cursor-pointer hover:bg-hi/40 transition-colors align-baseline select-none">📄 ${escapeHtml(label)}</span>`
      continue
    }

    // Atomic Date chip
    if (m.dateRef) {
      html += `<span data-date-ref="${escapeHtml(m.dateRef)}" data-raw-text="${escapeHtml(text)}" contenteditable="false" class="inline-flex items-center gap-1 mx-0.5 px-1.5 py-0.5 rounded-sm bg-pad border border-pad-rule text-ink-soft font-type text-[0.88em] align-baseline select-none">📅 ${escapeHtml(m.dateRef)}</span>`
      continue
    }

    // Atomic Inline LaTeX chip
    if (m.inlineLatex) {
      const rendered = renderLatexInline(m.inlineLatex)
      html += `<span data-inline-latex="${escapeHtml(m.inlineLatex)}" data-raw-text="${escapeHtml(text)}" contenteditable="false" title="Inline LaTeX: ${escapeHtml(m.inlineLatex)}" class="inline-flex items-center mx-0.5 px-1 py-0.5 rounded-xs bg-paper-shade/60 border border-pencil-mark/40 align-baseline cursor-pointer select-none">${rendered}</span>`
      continue
    }

    let inner = renderPlainSegmentWithFinds(
      text,
      spanStart,
      findRanges,
      docsByTitleLower,
      !m.code && !m.link,
    )

    // Preserve line breaks inside spans
    inner = inner.replace(/\n/g, "<br/>")

    const classes: string[] = []
    const styles: string[] = []

    if (m.bold) classes.push("font-bold")
    if (m.italic) classes.push("italic")
    if (m.underline) {
      classes.push("underline decoration-ink-you decoration-2 underline-offset-[3px]")
    }
    if (m.strike) {
      classes.push("line-through decoration-red/80 decoration-2 opacity-80")
    }
    if (m.code) {
      classes.push(
        "font-mono text-[0.88em] bg-paper-shade/90 text-marker border border-pencil-mark/40 px-1.5 py-0.5 rounded-xs",
      )
    }
    if (m.color) {
      styles.push(`color: ${escapeHtml(m.color)};`)
    }
    if (m.highlight) {
      styles.push(resolveHighlightCss(m.highlight))
      classes.push(
        "px-1 -mx-0.5 rounded-[3px_8px_4px_9px/8px_3px_9px_4px] [box-decoration-break:clone]",
      )
    }
    if (m.commentId) {
      classes.push(
        "bg-hi/35 border-b-2 border-dashed border-hi-deep cursor-pointer hover:bg-hi/55",
      )
    }

    if (m.link) {
      const attrs = [
        `href="${escapeHtml(m.link)}"`,
        `data-link-url="${escapeHtml(m.link)}"`,
        `target="_blank"`,
        `rel="noopener noreferrer"`,
        `class="${cn("text-link underline decoration-link/60 underline-offset-2 hover:text-link-hover cursor-pointer", ...classes)}"`,
        styles.length ? `style="${styles.join(" ")}"` : "",
      ]
        .filter(Boolean)
        .join(" ")
      html += `<a ${attrs}>${inner}</a>`
    } else if (classes.length > 0 || styles.length > 0 || m.commentId) {
      const attrs = [
        m.commentId ? `data-comment-id="${escapeHtml(m.commentId)}"` : "",
        classes.length ? `class="${classes.join(" ")}"` : "",
        styles.length ? `style="${styles.join(" ")}"` : "",
      ]
        .filter(Boolean)
        .join(" ")
      html += `<span ${attrs}>${inner}</span>`
    } else {
      html += inner
    }
  }

  return html
}

/**
 * Extract plain text matching `spansToPlainText` while honoring atomic `data-raw-text` chips.
 */
function extractPlainTextFromElement(root: HTMLElement): string {
  let out = ""
  function walk(node: Node) {
    if (node.nodeType === Node.TEXT_NODE) {
      out += node.textContent ?? ""
      return
    }
    if (node.nodeType === Node.ELEMENT_NODE) {
      const el = node as HTMLElement
      const raw = el.getAttribute("data-raw-text")
      if (raw !== null) {
        out += raw
        return
      }
      if (el.tagName === "BR") {
        out += "\n"
        return
      }
      for (let i = 0; i < el.childNodes.length; i++) {
        walk(el.childNodes[i])
      }
    }
  }
  walk(root)
  // Strip trailing synthetic browser <br> if empty
  if (out === "\n") return ""
  return out
}

function getDomOffsetFromBoundary(root: HTMLElement, targetNode: Node, targetOffset: number): number {
  let acc = 0
  let found = false

  function walk(node: Node) {
    if (found) return
    if (node === targetNode) {
      if (node.nodeType === Node.TEXT_NODE) {
        acc += targetOffset
      } else {
        for (let i = 0; i < targetOffset && i < node.childNodes.length; i++) {
          acc += measureNodeLength(node.childNodes[i])
        }
      }
      found = true
      return
    }
    if (node.nodeType === Node.TEXT_NODE) {
      acc += (node.textContent ?? "").length
      return
    }
    if (node.nodeType === Node.ELEMENT_NODE) {
      const el = node as HTMLElement
      const raw = el.getAttribute("data-raw-text")
      if (raw !== null) {
        if (el.contains(targetNode)) {
          found = true
          return
        }
        acc += raw.length
        return
      }
      if (el.tagName === "BR") {
        acc += 1
        return
      }
      for (let i = 0; i < el.childNodes.length; i++) {
        walk(el.childNodes[i])
        if (found) return
      }
    }
  }

  function measureNodeLength(node: Node): number {
    if (node.nodeType === Node.TEXT_NODE) return (node.textContent ?? "").length
    if (node.nodeType === Node.ELEMENT_NODE) {
      const el = node as HTMLElement
      const raw = el.getAttribute("data-raw-text")
      if (raw !== null) return raw.length
      if (el.tagName === "BR") return 1
      let sum = 0
      for (let i = 0; i < el.childNodes.length; i++) {
        sum += measureNodeLength(el.childNodes[i])
      }
      return sum
    }
    return 0
  }

  walk(root)
  return acc
}

function getSelectionOffsets(root: HTMLElement): { start: number; end: number } | null {
  const sel = window.getSelection()
  if (!sel || sel.rangeCount === 0) return null
  const range = sel.getRangeAt(0)
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) {
    return null
  }
  const start = getDomOffsetFromBoundary(root, range.startContainer, range.startOffset)
  const end = getDomOffsetFromBoundary(root, range.endContainer, range.endOffset)
  return { start: Math.min(start, end), end: Math.max(start, end) }
}

function locateBoundaryForOffset(
  root: HTMLElement,
  targetOffset: number,
): { node: Node; offset: number } {
  let remaining = Math.max(0, targetOffset)
  let lastValid: { node: Node; offset: number } = { node: root, offset: root.childNodes.length }

  function walk(node: Node): { node: Node; offset: number } | null {
    if (node.nodeType === Node.TEXT_NODE) {
      const len = (node.textContent ?? "").length
      if (remaining <= len) {
        return { node, offset: remaining }
      }
      remaining -= len
      lastValid = { node, offset: len }
      return null
    }
    if (node.nodeType === Node.ELEMENT_NODE) {
      const el = node as HTMLElement
      const raw = el.getAttribute("data-raw-text")
      if (raw !== null) {
        const parent = el.parentNode
        const idx = parent ? Array.prototype.indexOf.call(parent.childNodes, el) : 0
        if (remaining === 0 && parent) {
          return { node: parent, offset: idx }
        }
        if (remaining <= raw.length && parent) {
          return { node: parent, offset: idx + 1 }
        }
        remaining -= raw.length
        if (parent) lastValid = { node: parent, offset: idx + 1 }
        return null
      }
      if (el.tagName === "BR") {
        const parent = el.parentNode
        const idx = parent ? Array.prototype.indexOf.call(parent.childNodes, el) : 0
        if (remaining <= 1 && parent) {
          return { node: parent, offset: idx + (remaining === 0 ? 0 : 1) }
        }
        remaining -= 1
        if (parent) lastValid = { node: parent, offset: idx + 1 }
        return null
      }
      for (let i = 0; i < el.childNodes.length; i++) {
        const found = walk(el.childNodes[i])
        if (found) return found
      }
    }
    return null
  }

  return walk(root) ?? lastValid
}

function setSelectionOffsets(root: HTMLElement, start: number, end: number = start): void {
  const sel = window.getSelection()
  if (!sel) return
  try {
    const s = locateBoundaryForOffset(root, start)
    const e = locateBoundaryForOffset(root, end)
    const range = document.createRange()
    range.setStart(s.node, s.offset)
    range.setEnd(e.node, e.offset)
    sel.removeAllRanges()
    sel.addRange(range)
  } catch {
    // Fallback to end of element
    const range = document.createRange()
    range.selectNodeContents(root)
    range.collapse(false)
    sel.removeAllRanges()
    sel.addRange(range)
  }
}

function getCaretViewportRect(root: HTMLElement): { top: number; left: number } {
  const sel = window.getSelection()
  if (sel && sel.rangeCount > 0) {
    const range = sel.getRangeAt(0).cloneRange()
    range.collapse(false)
    const rects = range.getClientRects()
    if (rects.length > 0) {
      const r = rects[0]
      if (r.top !== 0 || r.left !== 0) {
        return { top: r.bottom + 4, left: r.left }
      }
    }
  }
  const host = root.getBoundingClientRect()
  return { top: host.bottom + 4, left: host.left }
}

export interface RichTextInputHandle {
  focus: (position?: "start" | "end" | number) => void
  getSelection: () => { start: number; end: number } | null
  setSelection: (start: number, end?: number) => void
  getCaretRect: () => { top: number; left: number }
}

export interface RichTextInputProps {
  blockId: BlockId
  kind: BlockKind
  spans: RichTextSpan[]
  allDocs: DocSummary[]
  placeholder?: string
  className?: string
  disabled?: boolean
  findRanges?: HighlightRange[]
  slashOpen: boolean
  mentionOpen: boolean
  onChangeSpans: (nextSpans: RichTextSpan[], immediate?: boolean) => void
  onTransformKind: (nextKind: BlockKind, nextSpans: RichTextSpan[]) => void
  onSplitBlock: (before: RichTextSpan[], after: RichTextSpan[]) => void
  onBackspaceAtStart: () => void
  onIndent: () => void
  onOutdent: () => void
  onFocusPrevBlock: () => void
  onFocusNextBlock: () => void
  onSelectionChange: (sel: TextSelectionState | null) => void
  onTriggerSlash: (trigger: SlashTriggerState | null) => void
  onTriggerMention: (trigger: MentionTriggerState | null) => void
  onOpenLinkEditor: (sel: TextSelectionState) => void
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
  onClickComment?: (commentId: string) => void
  onFocusBlock?: () => void
  registerHandle?: (blockId: BlockId, handle: RichTextInputHandle | null) => void
}

export const RichTextInput = React.memo(function RichTextInput({
  blockId,
  kind,
  spans,
  allDocs,
  placeholder = "Type '/' for commands, '@' to link a doc...",
  className,
  disabled = false,
  findRanges = [],
  slashOpen,
  mentionOpen,
  onChangeSpans,
  onTransformKind,
  onSplitBlock,
  onBackspaceAtStart,
  onIndent,
  onOutdent,
  onFocusPrevBlock,
  onFocusNextBlock,
  onSelectionChange,
  onTriggerSlash,
  onTriggerMention,
  onOpenLinkEditor,
  onOpenDoc,
  onClickComment,
  onFocusBlock,
  registerHandle,
}: RichTextInputProps) {
  const editorRef = React.useRef<HTMLDivElement | null>(null)
  /** CRITICAL: Android / CJK IME composition safety guard. */
  const isComposingRef = React.useRef(false)
  const lastLocalSpansJsonRef = React.useRef<string>("")
  const spansRef = React.useRef(spans)
  spansRef.current = spans

  const html = React.useMemo(
    () => renderSpansToHtml(spans, allDocs, findRanges),
    [spans, allDocs, findRanges],
  )
  const spansJson = React.useMemo(() => JSON.stringify(spans), [spans])
  const findKey = React.useMemo(() => JSON.stringify(findRanges), [findRanges])
  const lastFindKeyRef = React.useRef<string>(findKey)

  // Sync rendered HTML into DOM ONLY when NOT composing and when external change occurred
  React.useLayoutEffect(() => {
    const el = editorRef.current
    if (!el) return
    // NEVER overwrite DOM while an IME composition session is active!
    if (isComposingRef.current) return

    const isFocused = document.activeElement === el
    const findChanged = lastFindKeyRef.current !== findKey
    lastFindKeyRef.current = findKey

    if (isFocused && spansJson === lastLocalSpansJsonRef.current && !findChanged) {
      return
    }

    const savedSelection = isFocused ? getSelectionOffsets(el) : null
    if (el.innerHTML !== html) {
      el.innerHTML = html
    }
    lastLocalSpansJsonRef.current = spansJson

    if (isFocused && savedSelection) {
      const maxLen = spansToPlainText(spans).length
      setSelectionOffsets(
        el,
        Math.min(savedSelection.start, maxLen),
        Math.min(savedSelection.end, maxLen),
      )
    }
  }, [html, spans, spansJson, findKey])

  // Register imperative focus/caret handle synchronously after DOM sync so
  // block kind transforms that remount RichTextInput never drop fast keystrokes.
  React.useLayoutEffect(() => {
    if (!registerHandle) return
    const handle: RichTextInputHandle = {
      focus: (position = "end") => {
        const el = editorRef.current
        if (!el) return
        el.focus()
        const len = spansToPlainText(spansRef.current).length
        if (position === "start") {
          setSelectionOffsets(el, 0, 0)
        } else if (position === "end") {
          setSelectionOffsets(el, len, len)
        } else {
          const clamped = Math.max(0, Math.min(position, len))
          setSelectionOffsets(el, clamped, clamped)
        }
      },
      getSelection: () => {
        const el = editorRef.current
        return el ? getSelectionOffsets(el) : null
      },
      setSelection: (start: number, end?: number) => {
        const el = editorRef.current
        if (!el) return
        el.focus()
        setSelectionOffsets(el, start, end ?? start)
      },
      getCaretRect: () => {
        const el = editorRef.current
        return el ? getCaretViewportRect(el) : { top: 0, left: 0 }
      },
    }
    registerHandle(blockId, handle)
    return () => registerHandle(blockId, null)
  }, [blockId, registerHandle])

  const emitSelection = React.useCallback(() => {
    const el = editorRef.current
    if (!el || isComposingRef.current) return
    const offsets = getSelectionOffsets(el)
    if (!offsets || offsets.start === offsets.end) {
      onSelectionChange(null)
      return
    }
    const sel = window.getSelection()
    if (!sel || sel.rangeCount === 0) {
      onSelectionChange(null)
      return
    }
    const rect = sel.getRangeAt(0).getBoundingClientRect()
    if (rect.width === 0 && rect.height === 0) {
      onSelectionChange(null)
      return
    }
    const text = spansToPlainText(spansRef.current)
    onSelectionChange({
      blockId,
      start: offsets.start,
      end: offsets.end,
      selectedText: text.slice(offsets.start, offsets.end),
      rect: {
        top: rect.top,
        left: rect.left,
        width: rect.width,
        height: rect.height,
      },
      activeMarks: getActiveMarksInRange(spansRef.current, offsets.start, offsets.end),
    })
  }, [blockId, onSelectionChange])

  const evaluateTriggers = React.useCallback(
    (plainText: string, caretOffset: number) => {
      const el = editorRef.current
      if (!el) return
      const beforeCaret = plainText.slice(0, caretOffset)

      // Check `[[` trigger first
      const wikiMatch = /\[\[([^[\]\n]{0,40})$/.exec(beforeCaret)
      if (wikiMatch) {
        onTriggerSlash(null)
        onTriggerMention({
          blockId,
          trigger: "[[",
          triggerOffset: caretOffset - wikiMatch[0].length,
          query: wikiMatch[1],
          rect: getCaretViewportRect(el),
        })
        return
      }

      // Check `@` trigger (at start or after whitespace)
      const atMatch = /(?:^|\s)@([^\s@\n]{0,32})$/.exec(beforeCaret)
      if (atMatch) {
        const tokenLen = atMatch[1].length + 1
        onTriggerSlash(null)
        onTriggerMention({
          blockId,
          trigger: "@",
          triggerOffset: caretOffset - tokenLen,
          query: atMatch[1],
          rect: getCaretViewportRect(el),
        })
        return
      }

      // Check `/` slash command trigger (at start of block or after space)
      const slashMatch = /(?:^|\s)\/([^\s/\n]{0,24})$/.exec(beforeCaret)
      if (slashMatch) {
        const tokenLen = slashMatch[1].length + 1
        onTriggerMention(null)
        onTriggerSlash({
          blockId,
          triggerOffset: caretOffset - tokenLen,
          query: slashMatch[1],
          rect: getCaretViewportRect(el),
        })
        return
      }

      if (slashOpen) onTriggerSlash(null)
      if (mentionOpen) onTriggerMention(null)
    },
    [blockId, mentionOpen, onTriggerMention, onTriggerSlash, slashOpen],
  )

  const commitFromDom = React.useCallback(
    (immediate = false) => {
      const el = editorRef.current
      if (!el || isComposingRef.current) return

      const plainText = extractPlainTextFromElement(el)
      const offsets = getSelectionOffsets(el)
      const caret = offsets ? offsets.end : plainText.length

      // 1. Check block-level markdown prefix shortcuts
      const shortcut = detectBlockMarkdownShortcut(plainText, kind)
      if (shortcut) {
        onTriggerSlash(null)
        onTriggerMention(null)
        const nextSpans = shortcut.strippedText
          ? [{ text: shortcut.strippedText, marks: {} }]
          : []
        lastLocalSpansJsonRef.current = ""
        onTransformKind(shortcut.newKind, nextSpans)
        return
      }

      // 2. Apply diff to existing spans preserving marks/chips outside edited region
      let nextSpans = applyPlainTextDiff(spansRef.current, plainText)

      // 3. Apply inline markdown shortcuts (**bold**, *italic*, `code`, ~~strike~~, $latex$)
      const inlineRes = applyInlineMarkdownShortcuts(nextSpans)
      if (inlineRes.changed) {
        nextSpans = inlineRes.spans
        // Force DOM re-render so new bold/italic/code/latex markup appears immediately
        lastLocalSpansJsonRef.current = ""
        onChangeSpans(nextSpans, true)
      } else {
        lastLocalSpansJsonRef.current = JSON.stringify(nextSpans)
        onChangeSpans(nextSpans, immediate)
      }

      // 4. Evaluate `/` and `@` / `[[` menus
      evaluateTriggers(spansToPlainText(nextSpans), caret)
    },
    [evaluateTriggers, kind, onChangeSpans, onTransformKind, onTriggerMention, onTriggerSlash],
  )

  const handleCompositionStart = React.useCallback(() => {
    isComposingRef.current = true
  }, [])

  const handleCompositionEnd = React.useCallback(() => {
    isComposingRef.current = false
    commitFromDom(true)
  }, [commitFromDom])

  const handleInput = React.useCallback(() => {
    // Do NOT reconcile or mutate React/DOM state during IME composition!
    if (isComposingRef.current) return
    commitFromDom(false)
  }, [commitFromDom])

  const handleKeyDown = React.useCallback(
    (e: React.KeyboardEvent<HTMLDivElement>) => {
      // Never intercept keys while Android/CJK IME is actively composing!
      if (isComposingRef.current || e.nativeEvent.isComposing || e.keyCode === 229) {
        return
      }

      // Let open slash/mention menus handle navigation keys
      if (
        (slashOpen || mentionOpen) &&
        (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Enter" || e.key === "Escape")
      ) {
        return
      }

      const el = editorRef.current
      if (!el) return
      const mod = e.metaKey || e.ctrlKey

      // Inline formatting keyboard shortcuts
      if (mod && !e.altKey) {
        const lower = e.key.toLowerCase()
        const offsets = getSelectionOffsets(el)

        if (lower === "b" && offsets && offsets.start !== offsets.end) {
          e.preventDefault()
          lastLocalSpansJsonRef.current = ""
          onChangeSpans(toggleBooleanMarkInRange(spansRef.current, offsets.start, offsets.end, "bold"), true)
          return
        }
        if (lower === "i" && offsets && offsets.start !== offsets.end) {
          e.preventDefault()
          lastLocalSpansJsonRef.current = ""
          onChangeSpans(toggleBooleanMarkInRange(spansRef.current, offsets.start, offsets.end, "italic"), true)
          return
        }
        if (lower === "u" && offsets && offsets.start !== offsets.end) {
          e.preventDefault()
          lastLocalSpansJsonRef.current = ""
          onChangeSpans(toggleBooleanMarkInRange(spansRef.current, offsets.start, offsets.end, "underline"), true)
          return
        }
        if (lower === "e" && offsets && offsets.start !== offsets.end) {
          e.preventDefault()
          lastLocalSpansJsonRef.current = ""
          onChangeSpans(toggleBooleanMarkInRange(spansRef.current, offsets.start, offsets.end, "code"), true)
          return
        }
        if (lower === "s" && e.shiftKey && offsets && offsets.start !== offsets.end) {
          e.preventDefault()
          lastLocalSpansJsonRef.current = ""
          onChangeSpans(toggleBooleanMarkInRange(spansRef.current, offsets.start, offsets.end, "strike"), true)
          return
        }
        if (lower === "k") {
          e.preventDefault()
          if (offsets && offsets.start !== offsets.end) {
            const sel = window.getSelection()
            const rect = sel?.rangeCount ? sel.getRangeAt(0).getBoundingClientRect() : el.getBoundingClientRect()
            const text = spansToPlainText(spansRef.current)
            onOpenLinkEditor({
              blockId,
              start: offsets.start,
              end: offsets.end,
              selectedText: text.slice(offsets.start, offsets.end),
              rect: { top: rect.top, left: rect.left, width: rect.width, height: rect.height },
              activeMarks: getActiveMarksInRange(spansRef.current, offsets.start, offsets.end),
            })
          }
          return
        }
      }

      // Tab / Shift+Tab for indentation
      if (e.key === "Tab") {
        e.preventDefault()
        if (e.shiftKey) {
          onOutdent()
        } else {
          onIndent()
        }
        return
      }

      // Enter -> split block (Shift+Enter inserts soft newline)
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault()
        const offsets = getSelectionOffsets(el) ?? {
          start: spansToPlainText(spansRef.current).length,
          end: spansToPlainText(spansRef.current).length,
        }
        const curPlain = extractPlainTextFromElement(el)
        const synced = applyPlainTextDiff(spansRef.current, curPlain)
        const withoutSelection =
          offsets.start !== offsets.end
            ? replaceTextRange(synced, offsets.start, offsets.end, "")
            : synced
        const [beforeSpans, afterSpans] = splitSpansAtOffset(withoutSelection, offsets.start)
        lastLocalSpansJsonRef.current = ""
        onSplitBlock(beforeSpans, afterSpans)
        return
      }

      // Backspace at offset 0
      if (e.key === "Backspace") {
        const offsets = getSelectionOffsets(el)
        if (offsets && offsets.start === 0 && offsets.end === 0) {
          e.preventDefault()
          onBackspaceAtStart()
          return
        }
      }

      // ArrowUp / ArrowDown across blocks
      if (e.key === "ArrowUp") {
        const offsets = getSelectionOffsets(el)
        if (offsets && offsets.start === 0 && offsets.end === 0) {
          e.preventDefault()
          onFocusPrevBlock()
          return
        }
      }
      if (e.key === "ArrowDown") {
        const offsets = getSelectionOffsets(el)
        const len = spansToPlainText(spansRef.current).length
        if (offsets && offsets.start >= len && offsets.end >= len) {
          e.preventDefault()
          onFocusNextBlock()
          return
        }
      }
    },
    [
      blockId,
      mentionOpen,
      onBackspaceAtStart,
      onChangeSpans,
      onFocusNextBlock,
      onFocusPrevBlock,
      onIndent,
      onOpenLinkEditor,
      onOutdent,
      onSplitBlock,
      slashOpen,
    ],
  )

  const handleClick = React.useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      const target = e.target as HTMLElement | null
      if (!target) return

      const docRefEl = target.closest<HTMLElement>("[data-doc-ref]")
      if (docRefEl) {
        const targetId = docRefEl.getAttribute("data-doc-ref")
        if (targetId) {
          e.preventDefault()
          e.stopPropagation()
          onOpenDoc(targetId, {
            openIn: e.metaKey || e.ctrlKey ? "new-tab" : e.altKey ? "peek" : "active",
          })
          return
        }
      }

      const linkEl = target.closest<HTMLAnchorElement>("a[data-link-url]")
      if (linkEl && (e.metaKey || e.ctrlKey)) {
        const href = linkEl.getAttribute("data-link-url")
        if (href) {
          window.open(href, "_blank", "noopener,noreferrer")
          return
        }
      }

      const commentEl = target.closest<HTMLElement>("[data-comment-id]")
      if (commentEl && onClickComment) {
        const cid = commentEl.getAttribute("data-comment-id")
        if (cid) {
          onClickComment(cid)
        }
      }
    },
    [onClickComment, onOpenDoc],
  )

  const handlePaste = React.useCallback(
    (e: React.ClipboardEvent<HTMLDivElement>) => {
      if (isComposingRef.current) return
      // Only intercept plain text paste so formatting garbage from external apps doesn't pollute DOM
      const text = e.clipboardData.getData("text/plain")
      if (!text) return
      e.preventDefault()
      const el = editorRef.current
      if (!el) return
      const offsets = getSelectionOffsets(el) ?? {
        start: spansToPlainText(spansRef.current).length,
        end: spansToPlainText(spansRef.current).length,
      }
      const oldPlain = spansToPlainText(spansRef.current)
      const nextPlain = oldPlain.slice(0, offsets.start) + text + oldPlain.slice(offsets.end)
      const nextSpans = applyPlainTextDiff(spansRef.current, nextPlain)
      lastLocalSpansJsonRef.current = ""
      onChangeSpans(nextSpans, true)
      const nextCaret = offsets.start + text.length
      requestAnimationFrame(() => {
        if (editorRef.current) {
          setSelectionOffsets(editorRef.current, nextCaret, nextCaret)
        }
      })
    },
    [onChangeSpans],
  )

  const isEmpty = spansToPlainText(spans).length === 0

  return (
    <div
      ref={editorRef}
      role="textbox"
      aria-multiline="true"
      contentEditable={!disabled}
      suppressContentEditableWarning
      spellCheck
      data-slot="rich-text-input"
      data-block-id={blockId}
      data-empty={isEmpty ? "true" : undefined}
      data-placeholder={placeholder}
      onCompositionStart={handleCompositionStart}
      onCompositionEnd={handleCompositionEnd}
      onInput={handleInput}
      onKeyDown={handleKeyDown}
      onKeyUp={emitSelection}
      onMouseUp={emitSelection}
      onClick={handleClick}
      onPaste={handlePaste}
      onFocus={() => {
        onFocusBlock?.()
      }}
      onBlur={() => {
        if (!isComposingRef.current) {
          commitFromDom(true)
        }
      }}
      className={cn(
        "relative min-h-[1.5em] w-full break-words whitespace-pre-wrap outline-none caret-(--ll-caret)",
        "before:pointer-events-none before:absolute before:start-0 before:top-0 before:text-pencil-text/65 before:opacity-0 before:content-[attr(data-placeholder)]",
        "data-[empty=true]:focus:before:opacity-100",
        className,
      )}
    />
  )
})
