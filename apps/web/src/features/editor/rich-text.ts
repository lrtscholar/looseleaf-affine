import type { Block, BlockId, BlockKind, Doc, RichTextSpan, TextMarks } from "@/api/types"
import type { FindMatch } from "./types"

export function spansToPlainText(spans: RichTextSpan[] | undefined): string {
  if (!spans || spans.length === 0) return ""
  return spans.map((s) => s.text).join("")
}

export function plainSpan(text: string): RichTextSpan[] {
  return text ? [{ text, marks: {} }] : []
}

function marksEqual(a: TextMarks | undefined, b: TextMarks | undefined): boolean {
  const ma = a ?? {}
  const mb = b ?? {}
  return (
    Boolean(ma.bold) === Boolean(mb.bold) &&
    Boolean(ma.italic) === Boolean(mb.italic) &&
    Boolean(ma.underline) === Boolean(mb.underline) &&
    Boolean(ma.strike) === Boolean(mb.strike) &&
    Boolean(ma.code) === Boolean(mb.code) &&
    (ma.color ?? "") === (mb.color ?? "") &&
    (ma.highlight ?? "") === (mb.highlight ?? "") &&
    (ma.link ?? "") === (mb.link ?? "") &&
    (ma.inlineLatex ?? "") === (mb.inlineLatex ?? "") &&
    (ma.docRef ?? "") === (mb.docRef ?? "") &&
    (ma.dateRef ?? "") === (mb.dateRef ?? "") &&
    (ma.commentId ?? "") === (mb.commentId ?? "")
  )
}

function isChipMark(marks: TextMarks | undefined): boolean {
  if (!marks) return false
  return Boolean(marks.docRef || marks.dateRef || marks.inlineLatex)
}

function cleanMarks(marks: TextMarks): TextMarks {
  const out: TextMarks = {}
  if (marks.bold) out.bold = true
  if (marks.italic) out.italic = true
  if (marks.underline) out.underline = true
  if (marks.strike) out.strike = true
  if (marks.code) out.code = true
  if (marks.color) out.color = marks.color
  if (marks.highlight) out.highlight = marks.highlight
  if (marks.link) out.link = marks.link
  if (marks.inlineLatex) out.inlineLatex = marks.inlineLatex
  if (marks.docRef) out.docRef = marks.docRef
  if (marks.dateRef) out.dateRef = marks.dateRef
  if (marks.commentId) out.commentId = marks.commentId
  return out
}

export function normalizeSpans(spans: RichTextSpan[]): RichTextSpan[] {
  const out: RichTextSpan[] = []
  for (const raw of spans) {
    if (!raw.text) continue
    const marks = cleanMarks(raw.marks ?? {})
    const prev = out[out.length - 1]
    if (prev && !isChipMark(prev.marks) && !isChipMark(marks) && marksEqual(prev.marks, marks)) {
      prev.text += raw.text
    } else {
      out.push({ text: raw.text, marks })
    }
  }
  return out
}

/**
 * Flatten spans into per-character entries for exact range formatting / diffing.
 */
interface CharCell {
  ch: string
  marks: TextMarks
  chipGroup?: number
}

function spansToChars(spans: RichTextSpan[]): CharCell[] {
  const chars: CharCell[] = []
  let nextChipGroup = 1
  for (const span of spans) {
    const marks = cleanMarks(span.marks ?? {})
    const chipGroup = isChipMark(marks) ? nextChipGroup++ : undefined
    for (let i = 0; i < span.text.length; i++) {
      chars.push({ ch: span.text[i], marks, chipGroup })
    }
  }
  return chars
}

function charsToSpans(chars: CharCell[]): RichTextSpan[] {
  if (chars.length === 0) return []
  const spans: RichTextSpan[] = []
  let currentText = chars[0].ch
  let currentMarks = chars[0].marks
  let currentChipGroup = chars[0].chipGroup
  for (let i = 1; i < chars.length; i++) {
    const sameChip =
      isChipMark(currentMarks) &&
      currentChipGroup !== undefined &&
      currentChipGroup === chars[i].chipGroup
    if (marksEqual(currentMarks, chars[i].marks) && (!isChipMark(currentMarks) || sameChip)) {
      currentText += chars[i].ch
    } else {
      spans.push({ text: currentText, marks: cleanMarks(currentMarks) })
      currentText = chars[i].ch
      currentMarks = chars[i].marks
      currentChipGroup = chars[i].chipGroup
    }
  }
  spans.push({ text: currentText, marks: cleanMarks(currentMarks) })
  return normalizeSpans(spans)
}

export function getActiveMarksInRange(
  spans: RichTextSpan[],
  start: number,
  end: number,
): TextMarks {
  const chars = spansToChars(spans)
  const s = Math.max(0, Math.min(start, chars.length))
  const e = Math.max(s, Math.min(end, chars.length))
  if (s === e) {
    const idx = Math.max(0, s - 1)
    return chars[idx]?.marks ?? {}
  }
  const slice = chars.slice(s, e)
  const active: TextMarks = {}
  if (slice.every((c) => c.marks.bold)) active.bold = true
  if (slice.every((c) => c.marks.italic)) active.italic = true
  if (slice.every((c) => c.marks.underline)) active.underline = true
  if (slice.every((c) => c.marks.strike)) active.strike = true
  if (slice.every((c) => c.marks.code)) active.code = true
  const firstColor = slice[0]?.marks.color
  if (firstColor && slice.every((c) => c.marks.color === firstColor)) active.color = firstColor
  const firstHi = slice[0]?.marks.highlight
  if (firstHi && slice.every((c) => c.marks.highlight === firstHi)) active.highlight = firstHi
  const firstLink = slice[0]?.marks.link
  if (firstLink && slice.every((c) => c.marks.link === firstLink)) active.link = firstLink
  const firstLatex = slice[0]?.marks.inlineLatex
  if (firstLatex && slice.every((c) => c.marks.inlineLatex === firstLatex)) {
    active.inlineLatex = firstLatex
  }
  return active
}

export function applyMarkToRange(
  spans: RichTextSpan[],
  start: number,
  end: number,
  patch: Partial<TextMarks>,
): RichTextSpan[] {
  const chars = spansToChars(spans)
  const s = Math.max(0, Math.min(start, chars.length))
  const e = Math.max(s, Math.min(end, chars.length))
  if (s === e) return normalizeSpans(spans)
  const newChipGroup = isChipMark(patch) ? -1 : undefined
  for (let i = s; i < e; i++) {
    const next: TextMarks = { ...chars[i].marks }
    for (const [k, v] of Object.entries(patch) as [keyof TextMarks, unknown][]) {
      if (v === undefined || v === false || v === "") {
        delete next[k]
      } else {
        ;(next as Record<string, unknown>)[k] = v
      }
    }
    const cleaned = cleanMarks(next)
    chars[i] = {
      ch: chars[i].ch,
      marks: cleaned,
      chipGroup: isChipMark(cleaned) ? (newChipGroup ?? chars[i].chipGroup) : undefined,
    }
  }
  return charsToSpans(chars)
}

export function toggleBooleanMarkInRange(
  spans: RichTextSpan[],
  start: number,
  end: number,
  key: "bold" | "italic" | "underline" | "strike" | "code",
): RichTextSpan[] {
  const active = getActiveMarksInRange(spans, start, end)
  return applyMarkToRange(spans, start, end, { [key]: !active[key] })
}

export function replaceTextRange(
  spans: RichTextSpan[],
  start: number,
  end: number,
  replacement: string,
  overrideMarks?: TextMarks,
): RichTextSpan[] {
  const chars = spansToChars(spans)
  const s = Math.max(0, Math.min(start, chars.length))
  const e = Math.max(s, Math.min(end, chars.length))
  const inheritMarks = overrideMarks
    ? cleanMarks(overrideMarks)
    : cleanMarks(
        chars[s]?.marks && !isChipMark(chars[s].marks)
          ? chars[s].marks
          : chars[Math.max(0, s - 1)]?.marks && !isChipMark(chars[Math.max(0, s - 1)].marks)
            ? chars[Math.max(0, s - 1)].marks
            : {},
      )
  const insertedChipGroup = isChipMark(inheritMarks) ? -1 : undefined
  const inserted: CharCell[] = []
  for (let i = 0; i < replacement.length; i++) {
    inserted.push({ ch: replacement[i], marks: inheritMarks, chipGroup: insertedChipGroup })
  }
  const next = [...chars.slice(0, s), ...inserted, ...chars.slice(e)]
  return charsToSpans(next)
}

export function insertSpanAtOffset(
  spans: RichTextSpan[],
  offset: number,
  newSpan: RichTextSpan,
): RichTextSpan[] {
  const chars = spansToChars(spans)
  const pos = Math.max(0, Math.min(offset, chars.length))
  const before = charsToSpans(chars.slice(0, pos))
  const after = charsToSpans(chars.slice(pos))
  return normalizeSpans([...before, { text: newSpan.text, marks: cleanMarks(newSpan.marks) }, ...after])
}

/**
 * Minimal prefix/suffix diff to apply plain-text edits onto existing `RichTextSpan[]`
 * while preserving marks, links, docRef, dateRef, and comment highlights outside the edited slice.
 */
export function applyPlainTextDiff(spans: RichTextSpan[], newText: string): RichTextSpan[] {
  const oldText = spansToPlainText(spans)
  if (oldText === newText) return spans
  if (spans.length === 0) return plainSpan(newText)

  let prefix = 0
  const minLen = Math.min(oldText.length, newText.length)
  while (prefix < minLen && oldText[prefix] === newText[prefix]) {
    prefix++
  }

  let oldEnd = oldText.length
  let newEnd = newText.length
  while (
    oldEnd > prefix &&
    newEnd > prefix &&
    oldText[oldEnd - 1] === newText[newEnd - 1]
  ) {
    oldEnd--
    newEnd--
  }

  const insertedText = newText.slice(prefix, newEnd)
  return replaceTextRange(spans, prefix, oldEnd, insertedText)
}

export function splitSpansAtOffset(
  spans: RichTextSpan[],
  offset: number,
): [RichTextSpan[], RichTextSpan[]] {
  const chars = spansToChars(spans)
  const pos = Math.max(0, Math.min(offset, chars.length))
  return [charsToSpans(chars.slice(0, pos)), charsToSpans(chars.slice(pos))]
}

export function concatSpans(a: RichTextSpan[], b: RichTextSpan[]): RichTextSpan[] {
  return normalizeSpans([...a, ...b])
}

/**
 * Detects inline markdown patterns (when user types closing delimiter or space)
 * such as **bold**, *italic*, `code`, ~~strike~~, and $latex$.
 */
export function applyInlineMarkdownShortcuts(
  spans: RichTextSpan[],
): { spans: RichTextSpan[]; changed: boolean } {
  let changed = false
  const out: RichTextSpan[] = []

  const patterns: {
    regex: RegExp
    buildMark: (inner: string) => TextMarks
  }[] = [
    { regex: /\*\*([^*\n]+)\*\*/, buildMark: () => ({ bold: true }) },
    { regex: /~~([^~\n]+)~~/, buildMark: () => ({ strike: true }) },
    { regex: /`([^`\n]+)`/, buildMark: () => ({ code: true }) },
    { regex: /(?<!\*)\*([^*\n]+)\*(?!\*)/, buildMark: () => ({ italic: true }) },
    { regex: /(?<!\$)\$([^$\n]+)\$(?!\$)/, buildMark: (inner) => ({ inlineLatex: inner }) },
  ]

  for (const span of spans) {
    if (isChipMark(span.marks) || span.marks.code) {
      out.push(span)
      continue
    }
    let remaining = span.text
    let localHit = false
    while (remaining.length > 0) {
      let bestMatch: {
        index: number
        length: number
        inner: string
        mark: TextMarks
      } | null = null

      for (const p of patterns) {
        const m = p.regex.exec(remaining)
        if (m && m[1].trim().length > 0) {
          if (!bestMatch || m.index < bestMatch.index) {
            bestMatch = {
              index: m.index,
              length: m[0].length,
              inner: m[1],
              mark: p.buildMark(m[1]),
            }
          }
        }
      }

      if (!bestMatch) {
        out.push({ text: remaining, marks: span.marks })
        break
      }

      localHit = true
      changed = true
      if (bestMatch.index > 0) {
        out.push({ text: remaining.slice(0, bestMatch.index), marks: span.marks })
      }
      out.push({
        text: bestMatch.inner,
        marks: cleanMarks({ ...span.marks, ...bestMatch.mark }),
      })
      remaining = remaining.slice(bestMatch.index + bestMatch.length)
    }

    if (!localHit && span.text.length === 0) {
      out.push(span)
    }
  }

  return { spans: changed ? normalizeSpans(out) : spans, changed }
}

/**
 * Detects AFFiNE / Markdown block prefix shortcuts at the start of a text block.
 */
export function detectBlockMarkdownShortcut(
  text: string,
  currentKind: BlockKind,
): { newKind: BlockKind; strippedText: string } | null {
  if (
    currentKind.type !== "paragraph" &&
    currentKind.type !== "bulletedList" &&
    currentKind.type !== "numberedList" &&
    currentKind.type !== "todoList"
  ) {
    return null
  }

  // Heading # .. ######
  const headingMatch = /^(#{1,6})\s(.*)$/.exec(text)
  if (headingMatch) {
    return {
      newKind: { type: "heading", level: headingMatch[1].length, collapsed: false },
      strippedText: headingMatch[2],
    }
  }

  // Todo list [] / [ ] / [x]
  const todoMatch = /^\[([ xX]?)\]\s(.*)$/.exec(text)
  if (todoMatch) {
    return {
      newKind: {
        type: "todoList",
        checked: todoMatch[1].toLowerCase() === "x",
        collapsed: false,
      },
      strippedText: todoMatch[2],
    }
  }

  // Bulleted list - or *
  const bulletMatch = /^[-*]\s(.*)$/.exec(text)
  if (bulletMatch && currentKind.type !== "bulletedList") {
    return {
      newKind: { type: "bulletedList", collapsed: false },
      strippedText: bulletMatch[1],
    }
  }

  // Numbered list 1.
  const numMatch = /^\d+\.\s(.*)$/.exec(text)
  if (numMatch && currentKind.type !== "numberedList") {
    return {
      newKind: { type: "numberedList", collapsed: false },
      strippedText: numMatch[1],
    }
  }

  // Quote >
  const quoteMatch = /^>\s(.*)$/.exec(text)
  if (quoteMatch) {
    return {
      newKind: { type: "quote" },
      strippedText: quoteMatch[1],
    }
  }

  // Divider ---
  if (text === "---" || text === "***") {
    return {
      newKind: { type: "divider" },
      strippedText: "",
    }
  }

  // Code block ```lang + space or newline
  const codeMatch = /^```([a-zA-Z0-9_-]*)\s$/.exec(text)
  if (codeMatch) {
    const lang = codeMatch[1] || "typescript"
    return {
      newKind: {
        type: "code",
        language: lang,
        caption: "",
        lineNumbers: true,
        wrap: false,
        previewMode: lang === "mermaid" || lang === "svg" ? "split" : "code",
      },
      strippedText: "",
    }
  }

  // LaTeX block $$ + space
  if (text === "$$ ") {
    return {
      newKind: { type: "latex", equation: "" },
      strippedText: "",
    }
  }

  return null
}

/**
 * Find all case-insensitive text matches across visible blocks in a document.
 */
export function findMatchesInBlocks(blocks: Block[], query: string): FindMatch[] {
  const q = query.trim().toLowerCase()
  if (!q) return []
  const matches: FindMatch[] = []

  for (const block of blocks) {
    const text = spansToPlainText(block.content)
    const lower = text.toLowerCase()
    let from = 0
    let indexInBlock = 0
    while (from <= lower.length - q.length) {
      const idx = lower.indexOf(q, from)
      if (idx === -1) break
      matches.push({
        blockId: block.id,
        start: idx,
        end: idx + q.length,
        indexInBlock,
      })
      indexInBlock++
      from = idx + Math.max(1, q.length)
    }
  }

  return matches
}

export function replaceAllInSpans(
  spans: RichTextSpan[],
  query: string,
  replacement: string,
): { spans: RichTextSpan[]; count: number } {
  const q = query.toLowerCase()
  if (!q) return { spans, count: 0 }
  let current = spans
  let count = 0
  let searchFrom = 0

  while (true) {
    const text = spansToPlainText(current).toLowerCase()
    const idx = text.indexOf(q, searchFrom)
    if (idx === -1) break
    current = replaceTextRange(current, idx, idx + query.length, replacement)
    count++
    searchFrom = idx + replacement.length
  }

  return { spans: current, count }
}

/**
 * Collect the flat visible list of blocks in document reading order,
 * respecting collapsed headings (hiding subsequent sibling blocks until the next heading of <= level)
 * and collapsed list/container parents.
 */
export function collectVisibleBlockIds(
  doc: Doc,
  rootIds: BlockId[],
): { id: BlockId; depth: number; siblingIndex: number; numberedIndex: number }[] {
  const out: { id: BlockId; depth: number; siblingIndex: number; numberedIndex: number }[] = []
  const visited = new Set<BlockId>()

  function walkSiblings(ids: BlockId[], depth: number) {
    let collapsedHeadingLevel: number | null = null
    let numberedRun = 0

    for (let i = 0; i < ids.length; i++) {
      const id = ids[i]
      if (visited.has(id)) continue
      const block = doc.blocks[id]
      if (!block) continue

      // Check heading collapse state
      if (block.kind.type === "heading") {
        if (collapsedHeadingLevel !== null && block.kind.level > collapsedHeadingLevel) {
          continue
        }
        collapsedHeadingLevel = block.kind.collapsed ? block.kind.level : null
      } else if (collapsedHeadingLevel !== null) {
        continue
      }

      if (block.kind.type === "numberedList") {
        numberedRun += 1
      } else {
        numberedRun = 0
      }

      visited.add(id)
      out.push({ id, depth, siblingIndex: i, numberedIndex: numberedRun })

      const isCollapsedParent =
        (block.kind.type === "heading" && block.kind.collapsed) ||
        (block.kind.type === "bulletedList" && block.kind.collapsed) ||
        (block.kind.type === "numberedList" && block.kind.collapsed) ||
        (block.kind.type === "todoList" && block.kind.collapsed)

      if (!isCollapsedParent && block.children.length > 0) {
        walkSiblings(block.children, depth + 1)
      }
    }
  }

  walkSiblings(rootIds, 0)
  return out
}

export function formatListNumber(n: number, depth: number): string {
  const mod = depth % 3
  if (mod === 1) {
    // a, b, c ...
    const idx = ((n - 1) % 26)
    return `${String.fromCharCode(97 + idx)}.`
  }
  if (mod === 2) {
    // roman numerals i, ii, iii...
    const map: [number, string][] = [
      [10, "x"],
      [9, "ix"],
      [5, "v"],
      [4, "iv"],
      [1, "i"],
    ]
    let num = Math.max(1, n)
    let res = ""
    for (const [val, sym] of map) {
      while (num >= val) {
        res += sym
        num -= val
      }
    }
    return `${res}.`
  }
  return `${n}.`
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B"
  const units = ["B", "KB", "MB", "GB"]
  let val = bytes
  let u = 0
  while (val >= 1024 && u < units.length - 1) {
    val /= 1024
    u++
  }
  return `${val < 10 && u > 0 ? val.toFixed(1) : Math.round(val)} ${units[u]}`
}

export function isoDateOffset(daysOffset: number): string {
  const d = new Date()
  d.setDate(d.getDate() + daysOffset)
  const y = d.getFullYear()
  const m = String(d.getMonth() + 1).padStart(2, "0")
  const day = String(d.getDate()).padStart(2, "0")
  return `${y}-${m}-${day}`
}
