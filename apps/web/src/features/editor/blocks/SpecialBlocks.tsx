import * as React from "react"
import katex from "katex"
import { getBlobBase64, getBlobUrl, isTauriRuntime, rpcExpect, uploadBlob } from "@/api/client"
import type {
  Block,
  BlockKind,
  CodePreviewMode,
  Doc,
  DocMode,
  DocSummary,
  EmbedDocStyle,
  PaperStock,
  RichTextSpan,
  TextAlign,
  WebEmbedProvider,
} from "@/api/types"
import {
  Attachment,
  AttachmentAction,
  AttachmentActions,
  AttachmentContent,
  AttachmentDescription,
  AttachmentMedia,
  AttachmentTitle,
} from "@/components/ui/attachment"
import { Badge } from "@/components/ui/badge"
import { BookmarkRibbon } from "@/components/ui/bookmark"
import { Button } from "@/components/ui/button"
import {
  CodeBlock,
  CodeBlockActions,
  CodeBlockContent,
  CodeBlockCopy,
  CodeBlockHeader,
  CodeBlockTitle,
} from "@/components/ui/code-block"
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { DocIconView } from "../icon-utils"
import { formatBytes, plainSpan, spansToPlainText } from "../rich-text"

// -----------------------------------------------------------------------------
// Shared Helpers
// -----------------------------------------------------------------------------

const CODE_LANGUAGES = [
  "typescript",
  "rust",
  "python",
  "mermaid",
  "svg",
  "sql",
  "json",
  "bash",
  "html",
  "css",
  "markdown",
] as const

let mermaidInitialized = false
let mermaidRenderSeq = 0
const mermaidSvgCache = new Map<string, string>()

async function renderMermaidSvg(code: string): Promise<{ svg?: string; error?: string }> {
  const trimmed = code.trim()
  if (!trimmed) return { svg: "" }
  const cached = mermaidSvgCache.get(trimmed)
  if (cached !== undefined) return { svg: cached }
  try {
    const mod = await import("mermaid")
    const mermaid = mod.default ?? mod
    if (!mermaidInitialized) {
      mermaid.initialize({
        startOnLoad: false,
        theme: "neutral",
        securityLevel: "strict",
        fontFamily: '"Kevin Sans Hand", sans-serif',
      })
      mermaidInitialized = true
    }
    const id = `ll-mermaid-${++mermaidRenderSeq}`
    const result = await mermaid.render(id, trimmed)
    if (mermaidSvgCache.size > 64) {
      const oldest = mermaidSvgCache.keys().next().value
      if (oldest !== undefined) mermaidSvgCache.delete(oldest)
    }
    mermaidSvgCache.set(trimmed, result.svg)
    return { svg: result.svg }
  } catch (err) {
    return {
      error: err instanceof Error ? err.message : "Unable to render Mermaid diagram",
    }
  }
}

function sanitizeSvgMarkup(raw: string): string {
  const trimmed = raw.trim()
  if (!trimmed) return ""
  // Strip script tags, foreignObject, and inline event handlers
  return trimmed
    .replace(/<script[\s\S]*?<\/script>/gi, "")
    .replace(/<foreignObject[\s\S]*?<\/foreignObject>/gi, "")
    .replace(/\son[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, "")
    .replace(/javascript:/gi, "")
}

function useBlobImageSrc(workspaceId: string, blobHash: string): string | null {
  const [src, setSrc] = React.useState<string | null>(() =>
    blobHash && !isTauriRuntime() ? getBlobUrl(blobHash, workspaceId) : null,
  )

  React.useEffect(() => {
    if (!blobHash) {
      setSrc(null)
      return
    }
    if (!isTauriRuntime()) {
      setSrc(getBlobUrl(blobHash, workspaceId))
      return
    }
    let cancelled = false
    getBlobBase64(workspaceId, blobHash)
      .then((res) => {
        if (!cancelled) {
          setSrc(`data:${res.meta.mime};base64,${res.dataBase64}`)
        }
      })
      .catch(() => {
        if (!cancelled) setSrc(null)
      })
    return () => {
      cancelled = true
    }
  }, [workspaceId, blobHash])

  return src
}

// -----------------------------------------------------------------------------
// 1. Code Block (Syntax Highlight + Editable + Live Mermaid & SVG Preview)
// -----------------------------------------------------------------------------

export function CodeBlockView({
  block,
  defaultLineNumbers,
  onUpdateBlock,
}: {
  block: Block
  defaultLineNumbers: boolean
  onUpdateBlock: (patch: { kind?: BlockKind; content?: RichTextSpan[] }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "code") return null
  const kind = block.kind
  const sourceCode = spansToPlainText(block.content)
  const isMermaid = kind.language.toLowerCase() === "mermaid"
  const [localCode, setLocalCode] = React.useState(sourceCode)
  const [editing, setEditing] = React.useState(sourceCode.trim().length === 0)
  const [darkTone, setDarkTone] = React.useState(true)
  const [caption, setCaption] = React.useState(kind.caption)
  const [mermaidSvg, setMermaidSvg] = React.useState<string>(() =>
    isMermaid ? (mermaidSvgCache.get(sourceCode.trim()) ?? "") : "",
  )
  const [mermaidError, setMermaidError] = React.useState<string | null>(null)
  const composingRef = React.useRef(false)
  const captionComposingRef = React.useRef(false)

  React.useEffect(() => {
    if (!composingRef.current) setLocalCode(sourceCode)
  }, [sourceCode])

  React.useEffect(() => {
    if (!captionComposingRef.current) setCaption(kind.caption)
  }, [kind.caption])

  const isSvg = kind.language.toLowerCase() === "svg"
  const supportsPreview = isMermaid || isSvg
  const previewMode: CodePreviewMode = supportsPreview ? kind.previewMode : "code"
  const showLineNumbers = kind.lineNumbers ?? defaultLineNumbers

  // Render Mermaid diagram live when in preview or split mode
  React.useEffect(() => {
    if (!isMermaid || previewMode === "code") return
    const cached = mermaidSvgCache.get(localCode.trim())
    if (cached !== undefined) {
      setMermaidError(null)
      setMermaidSvg(cached)
      return
    }
    let cancelled = false
    const timer = window.setTimeout(() => {
      void renderMermaidSvg(localCode).then((res) => {
        if (cancelled) return
        if (res.error) {
          setMermaidError(res.error)
        } else {
          setMermaidError(null)
          setMermaidSvg(res.svg ?? "")
        }
      })
    }, 180)
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [isMermaid, localCode, previewMode])

  const sanitizedSvg = React.useMemo(
    () => (isSvg && previewMode !== "code" ? sanitizeSvgMarkup(localCode) : ""),
    [isSvg, localCode, previewMode],
  )

  const commitCode = (val: string, immediate = false) => {
    onUpdateBlock({ content: plainSpan(val) }, immediate)
  }

  return (
    <div data-testid={`code-block-${block.id}`} className="my-2 flex flex-col gap-1.5">
      <CodeBlock
        code={localCode}
        language={kind.language}
        lineNumbers={showLineNumbers}
        wrap={kind.wrap}
        tone={darkTone ? "dark" : "paper"}
        tape={false}
        tilt={false}
        seed={block.id}
        className="w-full"
      >
        <CodeBlockHeader className="flex-wrap gap-2">
          <div className="flex items-center gap-1.5">
            <Icon
              name={isMermaid ? "git-branch" : isSvg ? "file-code" : "code"}
              size={14}
            />
            <select
              aria-label="Code language"
              value={kind.language}
              onChange={(e) => {
                const lang = e.target.value
                const nextPreview: CodePreviewMode =
                  lang === "mermaid" || lang === "svg"
                    ? kind.previewMode === "code"
                      ? "split"
                      : kind.previewMode
                    : "code"
                onUpdateBlock(
                  {
                    kind: {
                      ...kind,
                      language: lang,
                      previewMode: nextPreview,
                    },
                  },
                  true,
                )
              }}
              className="rounded-xs border border-pencil-mark/50 bg-transparent px-1.5 py-0.5 font-mono text-xs text-inherit outline-none focus:border-focus"
            >
              {CODE_LANGUAGES.map((lang) => (
                <option key={lang} value={lang} className="bg-slip text-ink">
                  {lang}
                </option>
              ))}
            </select>
          </div>

          <CodeBlockTitle className="hidden text-xs opacity-70 sm:inline">
            {isMermaid ? "Mermaid Diagram" : isSvg ? "SVG Graphic" : ""}
          </CodeBlockTitle>

          <CodeBlockActions className="ms-auto flex-wrap gap-1">
            {supportsPreview && (
              <div className="me-1 flex items-center rounded-xs border border-pencil-mark/40 p-0.5">
                {(["code", "split", "preview"] as const).map((mode) => (
                  <button
                    key={mode}
                    type="button"
                    data-testid={`code-preview-mode-${mode}`}
                    onClick={() =>
                      onUpdateBlock({ kind: { ...kind, previewMode: mode } }, true)
                    }
                    className={cn(
                      "rounded-xs px-1.5 py-0.5 font-type text-[11px] capitalize transition-colors",
                      previewMode === mode
                        ? "bg-hi/80 font-bold text-ink"
                        : "opacity-75 hover:opacity-100",
                    )}
                  >
                    {mode}
                  </button>
                ))}
              </div>
            )}

            <Button
              type="button"
              size="xs"
              variant="ghost"
              title="Toggle line numbers"
              onClick={() =>
                onUpdateBlock(
                  { kind: { ...kind, lineNumbers: !showLineNumbers } },
                  true,
                )
              }
              className={cn(
                "font-mono text-[11px] text-inherit",
                showLineNumbers && "underline decoration-marker",
              )}
            >
              #
            </Button>

            <Button
              type="button"
              size="xs"
              variant="ghost"
              title="Toggle word wrap"
              onClick={() =>
                onUpdateBlock({ kind: { ...kind, wrap: !kind.wrap } }, true)
              }
              className={cn(
                "font-type text-[11px] text-inherit",
                kind.wrap && "underline decoration-marker",
              )}
            >
              wrap
            </Button>

            <Button
              type="button"
              size="xs"
              variant="ghost"
              title={editing ? "View highlighted" : "Edit code"}
              onClick={() => setEditing((v) => !v)}
              className="font-type text-[11px] text-inherit"
            >
              <Icon name={editing ? "eye" : "pencil"} size={12} />
              {editing ? "view" : "edit"}
            </Button>

            <Button
              type="button"
              size="xs"
              variant="ghost"
              title="Toggle paper/dark code theme"
              onClick={() => setDarkTone((v) => !v)}
              className="font-type text-[11px] text-inherit"
            >
              <Icon name={darkTone ? "sun" : "moon"} size={12} />
            </Button>

            <CodeBlockCopy />
          </CodeBlockActions>
        </CodeBlockHeader>

        <div
          className={cn(
            "grid min-w-0",
            previewMode === "split" ? "grid-cols-1 lg:grid-cols-2" : "grid-cols-1",
          )}
        >
          {/* Code pane */}
          {previewMode !== "preview" && (
            <div className={cn("min-w-0", previewMode === "split" && "border-b border-pencil-mark/30 lg:border-e lg:border-b-0")}>
              {editing ? (
                <textarea
                  value={localCode}
                  rows={Math.max(4, localCode.split("\n").length + 1)}
                  spellCheck={false}
                  dir="ltr"
                  placeholder={
                    isMermaid
                      ? "flowchart LR\n  A[Start] --> B[Looseleaf]"
                      : isSvg
                        ? '<svg viewBox="0 0 120 60" xmlns="http://www.w3.org/2000/svg">\n  <circle cx="60" cy="30" r="22" fill="#df6b3c" />\n</svg>'
                        : "// Write code..."
                  }
                  onCompositionStart={() => {
                    composingRef.current = true
                  }}
                  onCompositionEnd={(e) => {
                    composingRef.current = false
                    const val = e.currentTarget.value
                    setLocalCode(val)
                    commitCode(val, true)
                  }}
                  onChange={(e) => {
                    const val = e.target.value
                    setLocalCode(val)
                    if (!composingRef.current) commitCode(val, false)
                  }}
                  onBlur={() => {
                    if (!composingRef.current) commitCode(localCode, true)
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Tab") {
                      e.preventDefault()
                      const ta = e.currentTarget
                      const s = ta.selectionStart
                      const end = ta.selectionEnd
                      const next = localCode.slice(0, s) + "  " + localCode.slice(end)
                      setLocalCode(next)
                      commitCode(next, false)
                      requestAnimationFrame(() => {
                        ta.selectionStart = ta.selectionEnd = s + 2
                      })
                    }
                  }}
                  className={cn(
                    "block w-full resize-y bg-transparent px-4 py-3 font-mono text-[13.5px] leading-[1.65] text-inherit outline-none",
                    kind.wrap ? "whitespace-pre-wrap" : "whitespace-pre overflow-x-auto",
                  )}
                />
              ) : (
                <div
                  onClick={() => setEditing(true)}
                  title="Click to edit code"
                  className="cursor-text"
                >
                  <CodeBlockContent code={localCode || " "} language={kind.language} />
                </div>
              )}
            </div>
          )}

          {/* Live Mermaid / SVG Preview Pane */}
          {supportsPreview && previewMode !== "code" && (
            <div
              data-testid={`code-live-preview-${block.id}`}
              className="flex min-h-[140px] flex-col items-center justify-center overflow-x-auto bg-paper p-4 text-ink"
            >
              {isMermaid ? (
                mermaidError ? (
                  <div className="flex items-start gap-2 rounded-xs border border-red/50 bg-sticky-pink/40 px-3 py-2 text-xs text-red">
                    <Icon name="triangle-alert" size={14} className="mt-0.5 shrink-0" />
                    <span className="font-mono whitespace-pre-wrap">{mermaidError}</span>
                  </div>
                ) : mermaidSvg ? (
                  <div
                    className="w-full overflow-x-auto [&_svg]:mx-auto [&_svg]:max-w-full"
                    dangerouslySetInnerHTML={{ __html: mermaidSvg }}
                  />
                ) : (
                  <span className="text-xs italic text-ink-muted">
                    Enter Mermaid syntax to render live diagram...
                  </span>
                )
              ) : sanitizedSvg ? (
                <div
                  className="flex w-full items-center justify-center overflow-x-auto [&_svg]:max-h-80 [&_svg]:max-w-full"
                  dangerouslySetInnerHTML={{ __html: sanitizedSvg }}
                />
              ) : (
                <span className="text-xs italic text-ink-muted">
                  Enter SVG markup to render live preview...
                </span>
              )}
            </div>
          )}
        </div>
      </CodeBlock>

      {/* Editable Caption */}
      <input
        type="text"
        value={caption}
        placeholder="Add a caption..."
        onCompositionStart={() => {
          captionComposingRef.current = true
        }}
        onCompositionEnd={(e) => {
          captionComposingRef.current = false
          const val = e.currentTarget.value
          setCaption(val)
          onUpdateBlock({ kind: { ...kind, caption: val } }, true)
        }}
        onChange={(e) => {
          const val = e.target.value
          setCaption(val)
          if (!captionComposingRef.current) {
            onUpdateBlock({ kind: { ...kind, caption: val } }, false)
          }
        }}
        onBlur={() => {
          if (!captionComposingRef.current && caption !== kind.caption) {
            onUpdateBlock({ kind: { ...kind, caption } }, true)
          }
        }}
        className="w-full bg-transparent text-center font-hand text-xs italic text-ink-muted placeholder:text-pencil-text/45 focus:text-ink focus:outline-none"
      />
    </div>
  )
}

// -----------------------------------------------------------------------------
// 2. LaTeX Block (KaTeX Live Display Rendering + Click-to-Edit Source)
// -----------------------------------------------------------------------------

const LATEX_SNIPPETS = [
  { label: "a/b", tex: "\\frac{a}{b}" },
  { label: "Σ", tex: "\\sum_{i=1}^{n}" },
  { label: "∫", tex: "\\int_{a}^{b}" },
  { label: "√x", tex: "\\sqrt{x}" },
  { label: "α", tex: "\\alpha" },
  { label: "π", tex: "\\pi" },
  { label: "∞", tex: "\\infty" },
] as const

export function LatexBlockView({
  block,
  onUpdateBlock,
}: {
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "latex") return null
  const kind = block.kind
  const [equation, setEquation] = React.useState(kind.equation)
  const [editing, setEditing] = React.useState(!kind.equation.trim())
  const composingRef = React.useRef(false)

  React.useEffect(() => {
    if (!composingRef.current) setEquation(kind.equation)
  }, [kind.equation])

  const renderedHtml = React.useMemo(() => {
    if (!equation.trim()) return ""
    try {
      return katex.renderToString(equation, {
        displayMode: true,
        throwOnError: false,
        strict: false,
      })
    } catch {
      return ""
    }
  }, [equation])

  return (
    <Paper
      stock="slip"
      tilt={false}
      data-testid={`latex-block-${block.id}`}
      className="my-2 border border-pencil-mark/55 p-3"
    >
      <div
        onClick={() => setEditing(true)}
        title="Click to edit LaTeX equation"
        className="flex min-h-[54px] cursor-pointer items-center justify-center overflow-x-auto px-2 py-2"
      >
        {renderedHtml ? (
          <div
            className="text-ink"
            dangerouslySetInnerHTML={{ __html: renderedHtml }}
          />
        ) : (
          <span className="flex items-center gap-1.5 font-hand text-sm italic text-ink-muted">
            <Icon name="calculator" size={15} />
            Click to write a LaTeX equation...
          </span>
        )}
      </div>

      {editing && (
        <div className="mt-2 flex flex-col gap-2 border-t border-line-soft pt-2">
          <div className="flex flex-wrap items-center justify-between gap-1">
            <div className="flex flex-wrap items-center gap-1">
              {LATEX_SNIPPETS.map((s) => (
                <button
                  key={s.label}
                  type="button"
                  onClick={() => {
                    const next = equation ? `${equation} ${s.tex}` : s.tex
                    setEquation(next)
                    onUpdateBlock({ kind: { type: "latex", equation: next } }, true)
                  }}
                  className="rounded-xs border border-pencil-mark/50 bg-paper px-1.5 py-0.5 font-mono text-xs text-ink hover:bg-hi/40"
                >
                  {s.label}
                </button>
              ))}
            </div>
            <Button
              type="button"
              size="xs"
              variant="secondary"
              onClick={() => {
                onUpdateBlock({ kind: { type: "latex", equation } }, true)
                setEditing(false)
              }}
            >
              <Icon name="check" size={12} />
              Done
            </Button>
          </div>
          <textarea
            autoFocus
            rows={2}
            dir="ltr"
            spellCheck={false}
            value={equation}
            placeholder="\\sum_{n=1}^{\\infty} \\frac{1}{n^2} = \\frac{\\pi^2}{6}"
            onCompositionStart={() => {
              composingRef.current = true
            }}
            onCompositionEnd={(e) => {
              composingRef.current = false
              const val = e.currentTarget.value
              setEquation(val)
              onUpdateBlock({ kind: { type: "latex", equation: val } }, true)
            }}
            onChange={(e) => {
              const val = e.target.value
              setEquation(val)
              if (!composingRef.current) {
                onUpdateBlock({ kind: { type: "latex", equation: val } }, false)
              }
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape" || ((e.metaKey || e.ctrlKey) && e.key === "Enter")) {
                e.preventDefault()
                onUpdateBlock({ kind: { type: "latex", equation } }, true)
                setEditing(false)
              }
            }}
            className="w-full rounded-xs border border-pencil-mark bg-paper p-2 font-mono text-xs text-ink outline-none focus:border-focus"
          />
        </div>
      )}
    </Paper>
  )
}

// -----------------------------------------------------------------------------
// 3. Image Block (Local Upload / Drag-Drop / Paste, Resize, Rotate 90°, Lightbox)
// -----------------------------------------------------------------------------

export function ImageBlockView({
  workspaceId,
  block,
  onUpdateBlock,
}: {
  workspaceId: string
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "image") return null
  const kind = block.kind
  const [uploading, setUploading] = React.useState(false)
  const [dragOver, setDragOver] = React.useState(false)
  const [lightboxOpen, setLightboxOpen] = React.useState(false)
  const [caption, setCaption] = React.useState(kind.caption)
  const captionComposingRef = React.useRef(false)
  const fileInputRef = React.useRef<HTMLInputElement | null>(null)

  const imgSrc = useBlobImageSrc(workspaceId, kind.blobHash)
  const widthPct = kind.width ? Math.min(100, Math.max(25, kind.width)) : 100

  React.useEffect(() => {
    if (!captionComposingRef.current) setCaption(kind.caption)
  }, [kind.caption])

  const handleFile = async (file: File) => {
    if (!file.type.startsWith("image/")) return
    setUploading(true)
    try {
      const meta = await uploadBlob(workspaceId, file)
      onUpdateBlock(
        {
          kind: {
            ...kind,
            blobHash: meta.hash,
            caption: kind.caption || file.name.replace(/\.[^.]+$/, ""),
          },
        },
        true,
      )
    } finally {
      setUploading(false)
    }
  }

  return (
    <div
      data-testid={`image-block-${block.id}`}
      onDragOver={(e) => {
        e.preventDefault()
        setDragOver(true)
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={(e) => {
        e.preventDefault()
        setDragOver(false)
        const f = e.dataTransfer.files?.[0]
        if (f) void handleFile(f)
      }}
      onPaste={(e) => {
        const f = Array.from(e.clipboardData.files).find((x) => x.type.startsWith("image/"))
        if (f) {
          e.preventDefault()
          void handleFile(f)
        }
      }}
      className="my-2 flex flex-col items-center gap-2"
    >
      <input
        ref={fileInputRef}
        type="file"
        accept="image/*"
        className="hidden"
        onChange={(e) => {
          const f = e.target.files?.[0]
          if (f) void handleFile(f)
          e.target.value = ""
        }}
      />

      {!kind.blobHash || !imgSrc ? (
        <Paper
          stock="card"
          tilt={false}
          className={cn(
            "flex w-full flex-col items-center justify-center gap-2 border-2 border-dashed border-pencil-mark/70 px-6 py-8 text-center transition-colors",
            dragOver && "border-focus bg-hi/30",
          )}
        >
          <Icon name="image" size={28} className="text-ink-muted" />
          <div className="font-hand text-sm font-bold text-ink">
            {uploading ? "Saving image to local vault..." : "Drop an image, paste from clipboard, or pick a file"}
          </div>
          <Button
            type="button"
            size="xs"
            variant="outline"
            disabled={uploading}
            onClick={() => fileInputRef.current?.click()}
          >
            <Icon name="upload" size={13} />
            Choose Image
          </Button>
        </Paper>
      ) : (
        <Paper
          stock="photo"
          tilt={false}
          className="group/img relative flex flex-col items-center gap-2 border border-pencil-mark/40 p-3"
          style={{ width: `${widthPct}%`, maxWidth: "100%" }}
        >
          <div className="relative flex w-full items-center justify-center overflow-hidden bg-paper-shade/40">
            <img
              src={imgSrc}
              alt={caption || "Uploaded image"}
              onClick={() => setLightboxOpen(true)}
              style={{ transform: `rotate(${kind.rotation}deg)` }}
              className="max-h-[520px] w-full cursor-zoom-in object-contain transition-transform"
            />
          </div>

          {/* Image Controls Strip */}
          <div className="flex w-full flex-wrap items-center justify-between gap-2 text-xs text-ink-muted">
            <label className="flex items-center gap-1.5 font-type">
              <span>Size {widthPct}%</span>
              <input
                type="range"
                min={25}
                max={100}
                step={5}
                value={widthPct}
                onChange={(e) =>
                  onUpdateBlock({ kind: { ...kind, width: Number(e.target.value) } }, true)
                }
                className="w-24 accent-marker"
              />
            </label>

            <div className="flex items-center gap-1">
              <Button
                type="button"
                size="xs"
                variant="ghost"
                title="Rotate 90°"
                onClick={() =>
                  onUpdateBlock(
                    { kind: { ...kind, rotation: (kind.rotation + 90) % 360 } },
                    true,
                  )
                }
              >
                <Icon name="rotate-cw" size={13} />
                90°
              </Button>
              <Button
                type="button"
                size="xs"
                variant="ghost"
                title="Open Lightbox"
                onClick={() => setLightboxOpen(true)}
              >
                <Icon name="eye" size={13} />
                Zoom
              </Button>
              <Button
                type="button"
                size="xs"
                variant="ghost"
                title="Replace image"
                onClick={() => fileInputRef.current?.click()}
              >
                <Icon name="upload" size={13} />
              </Button>
            </div>
          </div>

          <input
            type="text"
            value={caption}
            placeholder="Write a photo caption..."
            onCompositionStart={() => {
              captionComposingRef.current = true
            }}
            onCompositionEnd={(e) => {
              captionComposingRef.current = false
              const val = e.currentTarget.value
              setCaption(val)
              onUpdateBlock({ kind: { ...kind, caption: val } }, true)
            }}
            onChange={(e) => {
              const val = e.target.value
              setCaption(val)
              if (!captionComposingRef.current) {
                onUpdateBlock({ kind: { ...kind, caption: val } }, false)
              }
            }}
            onBlur={() => {
              if (!captionComposingRef.current && caption !== kind.caption) {
                onUpdateBlock({ kind: { ...kind, caption } }, true)
              }
            }}
            className="w-full bg-transparent text-center font-script text-lg text-ink placeholder:text-pencil-text/50 focus:outline-none"
          />

          {/* Lightbox Modal */}
          <Dialog open={lightboxOpen} onOpenChange={setLightboxOpen}>
            <DialogContent className="max-w-4xl">
              <DialogHeader>
                <DialogTitle>{caption || "Image Preview"}</DialogTitle>
              </DialogHeader>
              <div className="flex max-h-[70vh] items-center justify-center overflow-auto bg-paper-shade/40 p-4">
                <img
                  src={imgSrc}
                  alt={caption || "Image lightbox"}
                  style={{ transform: `rotate(${kind.rotation}deg)` }}
                  className="max-h-[64vh] max-w-full object-contain"
                />
              </div>
              <div className="flex items-center justify-end gap-2">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    onUpdateBlock(
                      { kind: { ...kind, rotation: (kind.rotation + 90) % 360 } },
                      true,
                    )
                  }
                >
                  <Icon name="rotate-cw" size={14} />
                  Rotate 90°
                </Button>
                <Button type="button" size="sm" asChild>
                  <a href={imgSrc} download={caption || "image"}>
                    <Icon name="download" size={14} />
                    Download
                  </a>
                </Button>
              </div>
            </DialogContent>
          </Dialog>
        </Paper>
      )}
    </div>
  )
}

// -----------------------------------------------------------------------------
// 4. Attachment Block (Local File Upload -> Looseleaf Attachment Card)
// -----------------------------------------------------------------------------

export function AttachmentBlockView({
  workspaceId,
  block,
  onUpdateBlock,
}: {
  workspaceId: string
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "attachment") return null
  const kind = block.kind
  const [uploading, setUploading] = React.useState(false)
  const fileInputRef = React.useRef<HTMLInputElement | null>(null)

  const handleUpload = async (file: File) => {
    setUploading(true)
    try {
      const meta = await uploadBlob(workspaceId, file)
      onUpdateBlock(
        {
          kind: {
            type: "attachment",
            blobHash: meta.hash,
            filename: meta.filename,
            mime: meta.mime,
            sizeBytes: meta.sizeBytes,
          },
        },
        true,
      )
    } finally {
      setUploading(false)
    }
  }

  const handleDownload = async () => {
    if (!kind.blobHash) return
    if (isTauriRuntime()) {
      const data = await getBlobBase64(workspaceId, kind.blobHash)
      const a = document.createElement("a")
      a.href = `data:${data.meta.mime};base64,${data.dataBase64}`
      a.download = kind.filename || data.meta.filename
      a.click()
      return
    }
    const a = document.createElement("a")
    a.href = getBlobUrl(kind.blobHash, workspaceId)
    a.download = kind.filename || "attachment"
    a.click()
  }

  return (
    <div data-testid={`attachment-block-${block.id}`} className="my-2">
      <input
        ref={fileInputRef}
        type="file"
        className="hidden"
        onChange={(e) => {
          const f = e.target.files?.[0]
          if (f) void handleUpload(f)
          e.target.value = ""
        }}
      />

      {!kind.blobHash ? (
        <Paper
          stock="slip"
          tilt={false}
          className="flex items-center justify-between gap-3 border border-dashed border-pencil-mark px-4 py-3"
        >
          <div className="flex items-center gap-2 text-sm text-ink-soft">
            <Icon name="paperclip" size={16} />
            <span>{uploading ? "Uploading file to local storage..." : "Attach a local file"}</span>
          </div>
          <Button
            type="button"
            size="xs"
            variant="outline"
            disabled={uploading}
            onClick={() => fileInputRef.current?.click()}
          >
            <Icon name="upload" size={13} />
            Select File
          </Button>
        </Paper>
      ) : (
        <Attachment state={uploading ? "uploading" : "done"} className="w-full max-w-lg">
          <AttachmentMedia variant="icon">
            <Icon name="file" size={18} />
          </AttachmentMedia>
          <AttachmentContent>
            <AttachmentTitle>{kind.filename || "Attached File"}</AttachmentTitle>
            <AttachmentDescription>
              {kind.mime} · {formatBytes(kind.sizeBytes)}
            </AttachmentDescription>
          </AttachmentContent>
          <AttachmentActions>
            <AttachmentAction
              aria-label="Download attachment"
              title="Download"
              onClick={() => void handleDownload()}
            >
              <Icon name="download" size={14} />
            </AttachmentAction>
            <AttachmentAction
              aria-label="Replace attachment"
              title="Replace file"
              onClick={() => fileInputRef.current?.click()}
            >
              <Icon name="upload" size={14} />
            </AttachmentAction>
          </AttachmentActions>
        </Attachment>
      )}
    </div>
  )
}

// -----------------------------------------------------------------------------
// 5. Bookmark Block (Tactile Looseleaf Slip + BookmarkRibbon)
// -----------------------------------------------------------------------------

export function BookmarkBlockView({
  block,
  onUpdateBlock,
}: {
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "bookmark") return null
  const kind = block.kind
  const [editing, setEditing] = React.useState(!kind.url)
  const [url, setUrl] = React.useState(kind.url)
  const [title, setTitle] = React.useState(kind.title)
  const [description, setDescription] = React.useState(kind.description)

  React.useEffect(() => {
    setUrl(kind.url)
    setTitle(kind.title)
    setDescription(kind.description)
  }, [kind.url, kind.title, kind.description])

  const domain = React.useMemo(() => {
    try {
      return url ? new URL(url.startsWith("http") ? url : `https://${url}`).hostname : ""
    } catch {
      return url
    }
  }, [url])

  const saveBookmark = (e: React.FormEvent) => {
    e.preventDefault()
    const cleanUrl = url.trim()
    onUpdateBlock(
      {
        kind: {
          ...kind,
          url: cleanUrl,
          title: title.trim() || domain || cleanUrl,
          description: description.trim(),
        },
      },
      true,
    )
    setEditing(false)
  }

  return (
    <Paper
      stock="slip"
      tilt={false}
      data-testid={`bookmark-block-${block.id}`}
      className="relative my-2 border border-pencil-mark/60 px-4 py-3"
    >
      <BookmarkRibbon tone="tomato" className="absolute -top-2 end-4 h-10 w-6" />

      {editing ? (
        <form onSubmit={saveBookmark} className="flex flex-col gap-2 pe-8">
          <div className="flex items-center gap-1.5 text-xs font-type text-ink-muted">
            <Icon name="bookmark" size={13} />
            Bookmark Card
          </div>
          <input
            type="url"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder="https://..."
            required
            className="h-8 rounded-xs border border-pencil-mark bg-paper px-2.5 font-mono text-xs text-ink outline-none focus:border-focus"
          />
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Bookmark title"
            className="h-8 rounded-xs border border-pencil-mark bg-paper px-2.5 font-hand text-sm font-bold text-ink outline-none focus:border-focus"
          />
          <input
            type="text"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Short description..."
            className="h-8 rounded-xs border border-pencil-mark bg-paper px-2.5 font-hand text-xs text-ink outline-none focus:border-focus"
          />
          <div className="flex justify-end gap-1.5">
            {kind.url ? (
              <Button type="button" size="xs" variant="ghost" onClick={() => setEditing(false)}>
                Cancel
              </Button>
            ) : null}
            <Button type="submit" size="xs">
              Save Bookmark
            </Button>
          </div>
        </form>
      ) : (
        <div className="flex items-start justify-between gap-3 pe-8">
          <a
            href={kind.url.startsWith("http") ? kind.url : `https://${kind.url}`}
            target="_blank"
            rel="noopener noreferrer"
            className="min-w-0 flex-1 space-y-0.5 hover:opacity-90"
          >
            <div className="flex items-center gap-1.5 font-hand text-base font-bold text-ink-you underline decoration-ink-you/40 underline-offset-2">
              <Icon name="globe" size={15} className="shrink-0" />
              <span className="truncate">{kind.title || kind.url}</span>
            </div>
            {kind.description ? (
              <p className="line-clamp-2 text-sm text-ink-soft">{kind.description}</p>
            ) : null}
            <div className="flex items-center gap-1 font-mono text-xs text-ink-muted">
              <Icon name="link" size={11} />
              <span className="truncate">{domain || kind.url}</span>
            </div>
          </a>
          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            title="Edit bookmark"
            onClick={() => setEditing(true)}
          >
            <Icon name="pencil" size={13} />
          </Button>
        </div>
      )}
    </Paper>
  )
}

// -----------------------------------------------------------------------------
// 6. Simple Table Block (Editable Cells, +Row/+Col, Delete, Header Toggle, Alignment)
// -----------------------------------------------------------------------------

export function SimpleTableBlockView({
  block,
  onUpdateBlock,
}: {
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "simpleTable") return null
  const kind = block.kind
  const colCount = Math.max(
    1,
    kind.alignments.length,
    ...kind.rows.map((r) => r.length),
  )

  const normalizedRows: RichTextSpan[][][] = kind.rows.map((row) => {
    const padded = [...row]
    while (padded.length < colCount) padded.push([])
    return padded
  })

  const alignments: TextAlign[] = Array.from(
    { length: colCount },
    (_, i) => kind.alignments[i] ?? "left",
  )

  const updateTable = (
    nextRows: RichTextSpan[][][],
    nextHeaders = kind.headers,
    nextAlignments = alignments,
  ) => {
    onUpdateBlock(
      {
        kind: {
          type: "simpleTable",
          headers: nextHeaders,
          rows: nextRows,
          alignments: nextAlignments,
        },
      },
      true,
    )
  }

  const cycleAlign = (colIdx: number) => {
    const order: TextAlign[] = ["left", "center", "right"]
    const cur = alignments[colIdx]
    const next = order[(order.indexOf(cur) + 1) % order.length]
    const updated = alignments.map((a, i) => (i === colIdx ? next : a))
    updateTable(normalizedRows, kind.headers, updated)
  }

  const addRow = () => {
    const newRow = Array.from({ length: colCount }, () => [] as RichTextSpan[])
    updateTable([...normalizedRows, newRow])
  }

  const addCol = () => {
    const nextRows = normalizedRows.map((row) => [...row, [] as RichTextSpan[]])
    updateTable(nextRows, kind.headers, [...alignments, "left"])
  }

  const deleteRow = (rowIdx: number) => {
    if (normalizedRows.length <= 1) return
    updateTable(normalizedRows.filter((_, i) => i !== rowIdx))
  }

  const deleteCol = (colIdx: number) => {
    if (colCount <= 1) return
    const nextRows = normalizedRows.map((row) => row.filter((_, i) => i !== colIdx))
    const nextAlign = alignments.filter((_, i) => i !== colIdx)
    updateTable(nextRows, kind.headers, nextAlign)
  }

  return (
    <div data-testid={`simple-table-${block.id}`} className="my-3 flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center justify-between gap-1.5 text-xs text-ink-muted">
        <div className="flex items-center gap-1.5">
          <Button
            type="button"
            size="xs"
            variant={kind.headers ? "secondary" : "ghost"}
            onClick={() => updateTable(normalizedRows, !kind.headers, alignments)}
          >
            Header Row: {kind.headers ? "On" : "Off"}
          </Button>
        </div>
        <div className="flex items-center gap-1">
          <Button type="button" size="xs" variant="outline" onClick={addRow}>
            <Icon name="plus" size={12} />
            Row
          </Button>
          <Button type="button" size="xs" variant="outline" onClick={addCol}>
            <Icon name="plus" size={12} />
            Col
          </Button>
        </div>
      </div>

      <div className="overflow-x-auto rounded-xs border border-pencil-mark/70 bg-paper">
        <table className="w-full border-collapse text-sm">
          <thead>
            <tr className="border-b border-line-soft bg-paper-shade/50">
              {alignments.map((align, colIdx) => (
                <th
                  key={`ctrl-${colIdx}`}
                  className="border-e border-line-soft px-2 py-1 text-xs font-normal text-ink-muted last:border-e-0"
                >
                  <div className="flex items-center justify-between gap-1">
                    <button
                      type="button"
                      title={`Align column (${align}) — click to cycle L/C/R`}
                      onClick={() => cycleAlign(colIdx)}
                      className="rounded-xs px-1 font-mono text-[11px] uppercase hover:bg-hi/40 hover:text-ink"
                    >
                      {align === "left" ? "L" : align === "center" ? "C" : "R"}
                    </button>
                    {colCount > 1 && (
                      <button
                        type="button"
                        aria-label={`Delete column ${colIdx + 1}`}
                        onClick={() => deleteCol(colIdx)}
                        className="rounded-xs p-0.5 text-ink-muted hover:text-red"
                      >
                        <Icon name="x" size={11} />
                      </button>
                    )}
                  </div>
                </th>
              ))}
              <th className="w-8" />
            </tr>
          </thead>
          <tbody>
            {normalizedRows.map((row, rowIdx) => {
              const isHeader = kind.headers && rowIdx === 0
              return (
                <tr
                  key={rowIdx}
                  className={cn(
                    "border-b border-line-soft last:border-b-0",
                    isHeader && "bg-pad/70 font-bold",
                  )}
                >
                  {row.map((cell, colIdx) => {
                    const text = spansToPlainText(cell)
                    const alignClass =
                      alignments[colIdx] === "center"
                        ? "text-center"
                        : alignments[colIdx] === "right"
                          ? "text-right"
                          : "text-left"
                    return (
                      <td
                        key={`${rowIdx}-${colIdx}`}
                        className="border-e border-line-soft p-0 last:border-e-0"
                      >
                        <TableCellInput
                          value={text}
                          alignClass={alignClass}
                          isHeader={isHeader}
                          onCommit={(val) => {
                            const nextRows = normalizedRows.map((r, ri) =>
                              ri === rowIdx
                                ? r.map((c, ci) => (ci === colIdx ? plainSpan(val) : c))
                                : r,
                            )
                            updateTable(nextRows)
                          }}
                        />
                      </td>
                    )
                  })}
                  <td className="w-8 text-center">
                    {normalizedRows.length > 1 && (
                      <button
                        type="button"
                        aria-label={`Delete row ${rowIdx + 1}`}
                        onClick={() => deleteRow(rowIdx)}
                        className="rounded-xs p-1 text-ink-muted hover:text-red"
                      >
                        <Icon name="trash" size={12} />
                      </button>
                    )}
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>
    </div>
  )
}

function TableCellInput({
  value,
  alignClass,
  isHeader,
  onCommit,
}: {
  value: string
  alignClass: string
  isHeader: boolean
  onCommit: (next: string) => void
}) {
  const [local, setLocal] = React.useState(value)
  const composingRef = React.useRef(false)

  React.useEffect(() => {
    if (!composingRef.current) setLocal(value)
  }, [value])

  return (
    <input
      type="text"
      value={local}
      onCompositionStart={() => {
        composingRef.current = true
      }}
      onCompositionEnd={(e) => {
        composingRef.current = false
        const val = e.currentTarget.value
        setLocal(val)
        onCommit(val)
      }}
      onChange={(e) => {
        setLocal(e.target.value)
      }}
      onBlur={() => {
        if (!composingRef.current && local !== value) {
          onCommit(local)
        }
      }}
      className={cn(
        "w-full min-w-[90px] bg-transparent px-2.5 py-1.5 font-hand text-sm text-ink outline-none focus:bg-hi/20",
        alignClass,
        isHeader && "font-bold",
      )}
    />
  )
}

// -----------------------------------------------------------------------------
// 7. EmbedDoc Block (Live Preview Card of Another Workspace Doc)
// -----------------------------------------------------------------------------

export function EmbedDocBlockView({
  workspaceId,
  block,
  allDocs,
  currentDocId,
  onUpdateBlock,
  onOpenDoc,
}: {
  workspaceId: string
  block: Block
  allDocs: DocSummary[]
  currentDocId: string
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
}) {
  if (block.kind.type !== "embedDoc") return null
  const kind = block.kind
  const targetSummary = allDocs.find((d) => d.id === kind.targetDocId)
  const [previewDoc, setPreviewDoc] = React.useState<Doc | null>(null)

  React.useEffect(() => {
    if (!kind.targetDocId) {
      setPreviewDoc(null)
      return
    }
    let cancelled = false
    rpcExpect(
      { op: "getDoc", params: { workspaceId, docId: kind.targetDocId } },
      "doc",
    )
      .then((res) => {
        if (!cancelled) setPreviewDoc(res.value)
      })
      .catch(() => {
        if (!cancelled) setPreviewDoc(null)
      })
    return () => {
      cancelled = true
    }
  }, [workspaceId, kind.targetDocId])

  const selectableDocs = React.useMemo(
    () => allDocs.filter((d) => !d.trashed && d.id !== currentDocId),
    [allDocs, currentDocId],
  )

  if (!kind.targetDocId) {
    return (
      <Paper
        stock="card"
        tilt={false}
        data-testid={`embed-doc-${block.id}`}
        className="my-2 flex flex-wrap items-center gap-2 border border-dashed border-pencil-mark px-4 py-3"
      >
        <Icon name="file-plus" size={16} className="text-ink-you" />
        <span className="text-sm font-bold text-ink">Choose a document to embed:</span>
        <select
          defaultValue=""
          onChange={(e) => {
            if (e.target.value) {
              onUpdateBlock(
                { kind: { ...kind, targetDocId: e.target.value } },
                true,
              )
            }
          }}
          className="rounded-xs border border-pencil-mark bg-paper px-2 py-1 font-hand text-sm text-ink"
        >
          <option value="" disabled>
            Select document...
          </option>
          {selectableDocs.map((d) => (
            <option key={d.id} value={d.id}>
              {d.title || "Untitled"}
            </option>
          ))}
        </select>
      </Paper>
    )
  }

  const snippetLines = React.useMemo(() => {
    if (!previewDoc) return []
    return previewDoc.rootBlockIds
      .slice(0, 3)
      .map((id) => spansToPlainText(previewDoc.blocks[id]?.content))
      .filter((s) => s.trim().length > 0)
  }, [previewDoc])

  return (
    <Paper
      stock={kind.style === "syncedBlock" ? "pad" : "card"}
      tilt={false}
      data-testid={`embed-doc-${block.id}`}
      className="my-2 border border-pencil-mark/65 px-4 py-3"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <button
          type="button"
          onClick={() => onOpenDoc(kind.targetDocId, { openIn: "active" })}
          className="flex min-w-0 items-center gap-2 text-start font-hand text-base font-bold text-ink-you hover:underline"
        >
          <DocIconView icon={targetSummary?.icon ?? previewDoc?.meta.icon} size={18} />
          <span className="truncate">
            {targetSummary?.title ?? previewDoc?.meta.title ?? "Embedded Document"}
          </span>
        </button>

        <div className="flex items-center gap-1">
          <select
            aria-label="Embed display style"
            value={kind.style}
            onChange={(e) =>
              onUpdateBlock(
                { kind: { ...kind, style: e.target.value as EmbedDocStyle } },
                true,
              )
            }
            className="rounded-xs border border-pencil-mark/50 bg-paper px-1.5 py-0.5 font-type text-xs text-ink"
          >
            <option value="card">Card</option>
            <option value="syncedBlock">Synced</option>
            <option value="link">Compact</option>
          </select>
          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            title="Peek document"
            onClick={() => onOpenDoc(kind.targetDocId, { openIn: "peek" })}
          >
            <Icon name="eye" size={13} />
          </Button>
          <Button
            type="button"
            size="icon-xs"
            variant="ghost"
            title="Open in new tab"
            onClick={() => onOpenDoc(kind.targetDocId, { openIn: "new-tab" })}
          >
            <Icon name="external-link" size={13} />
          </Button>
        </div>
      </div>

      {kind.style !== "link" && (
        <div className="mt-2 space-y-1 border-t border-line-soft/70 pt-2 text-sm text-ink-soft">
          {snippetLines.length > 0 ? (
            snippetLines.map((line, i) => (
              <p key={i} className="line-clamp-1">
                {line}
              </p>
            ))
          ) : targetSummary?.excerpt ? (
            <p className="line-clamp-2">{targetSummary.excerpt}</p>
          ) : (
            <p className="italic text-ink-muted">Click title to open this document.</p>
          )}
          {targetSummary && (
            <div className="pt-1 font-type text-xs text-ink-muted">
              {targetSummary.blockCount} blocks · {targetSummary.wordCount} words · {targetSummary.primaryMode}
            </div>
          )}
        </div>
      )}
    </Paper>
  )
}

// -----------------------------------------------------------------------------
// 8. SurfaceRef Block (Live Portal to Edgeless Frame or Group)
// -----------------------------------------------------------------------------

export function SurfaceRefBlockView({
  doc,
  allDocs,
  block,
  onUpdateBlock,
  onOpenDoc,
}: {
  doc: Doc
  allDocs: DocSummary[]
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
}) {
  if (block.kind.type !== "surfaceRef") return null
  const kind = block.kind

  const framesAndGroups = React.useMemo(
    () =>
      Object.values(doc.elements).filter(
        (el) => el.kind.type === "frame" || el.kind.type === "group",
      ),
    [doc.elements],
  )

  const targetEl = kind.targetElementId ? doc.elements[kind.targetElementId] : undefined

  const childElements = React.useMemo(() => {
    if (!targetEl) return []
    if (targetEl.kind.type === "frame") {
      return Object.values(doc.elements).filter(
        (el) => el.id !== targetEl.id && el.frameId === targetEl.id,
      )
    }
    if (targetEl.kind.type === "group") {
      return targetEl.kind.childIds
        .map((id) => doc.elements[id])
        .filter((x): x is NonNullable<typeof x> => Boolean(x))
    }
    return []
  }, [doc.elements, targetEl])

  // If the target element belongs to another edgeless doc mentioned in caption (e.g. seeded Welcome doc),
  // locate that doc gracefully so "Open in Edgeless" navigates right to it!
  const fallbackTargetDoc = React.useMemo(() => {
    if (targetEl) return doc.id
    const capLower = kind.caption.toLowerCase()
    const match = allDocs.find(
      (d) => !d.trashed && d.id !== doc.id && capLower.includes(d.title.toLowerCase()),
    )
    return match?.id ?? doc.id
  }, [allDocs, doc.id, kind.caption, targetEl])

  const portalTitle =
    targetEl?.kind.type === "frame" || targetEl?.kind.type === "group"
      ? targetEl.kind.title || "Untitled Frame"
      : kind.caption || "Edgeless Surface Portal"

  return (
    <Paper
      stock="dot-grid"
      tilt={false}
      data-testid={`surface-ref-${block.id}`}
      className="my-2 border border-pencil-mark/70 p-3.5"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <span className="flex size-7 items-center justify-center rounded-xs bg-sticky-blue/70 text-ink">
            <Icon name="frame" size={16} />
          </span>
          <div>
            <div className="font-hand text-sm font-bold text-ink">{portalTitle}</div>
            <div className="font-type text-xs text-ink-muted">
              {targetEl
                ? `${targetEl.kind.type === "frame" ? "Frame" : "Group"} · ${childElements.length} element${childElements.length === 1 ? "" : "s"}`
                : "Edgeless Whiteboard Portal"}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          {framesAndGroups.length > 0 && (
            <select
              aria-label="Select frame or group"
              value={targetEl ? targetEl.id : ""}
              onChange={(e) => {
                const el = doc.elements[e.target.value]
                if (!el) return
                const title =
                  el.kind.type === "frame" || el.kind.type === "group" ? el.kind.title : "Surface Portal"
                onUpdateBlock(
                  {
                    kind: {
                      type: "surfaceRef",
                      targetElementId: el.id,
                      caption: title,
                    },
                  },
                  true,
                )
              }}
              className="rounded-xs border border-pencil-mark/60 bg-paper px-2 py-1 font-hand text-xs text-ink"
            >
              <option value="">Link frame/group...</option>
              {framesAndGroups.map((fg) => (
                <option key={fg.id} value={fg.id}>
                  {fg.kind.type === "frame" || fg.kind.type === "group" ? fg.kind.title || fg.id : fg.id}
                </option>
              ))}
            </select>
          )}
          <Button
            type="button"
            size="xs"
            variant="secondary"
            data-testid={`surface-ref-open-${block.id}`}
            onClick={() =>
              onOpenDoc(fallbackTargetDoc, {
                mode: "edgeless",
                focusElementId: kind.targetElementId || undefined,
              })
            }
          >
            <Icon name="arrow-up-right" size={13} />
            Open in Edgeless
          </Button>
        </div>
      </div>

      {/* Miniature Wireframe Preview of Frame/Group */}
      {targetEl && (
        <div className="mt-3 flex h-24 items-center justify-center rounded-xs border border-dashed border-pencil-mark/60 bg-paper/75 p-2">
          {childElements.length === 0 ? (
            <span className="text-xs italic text-ink-muted">
              Empty {targetEl.kind.type} — open in Edgeless to draw shapes &amp; sticky notes
            </span>
          ) : (
            <div className="flex flex-wrap items-center justify-center gap-2">
              {childElements.slice(0, 6).map((ch) => (
                <Badge key={ch.id} variant="outline" size="sm">
                  {ch.kind.type === "stickyNote"
                    ? ch.kind.text.slice(0, 18) || "Sticky"
                    : ch.kind.type === "shape"
                      ? ch.kind.text.slice(0, 18) || ch.kind.shapeType
                      : ch.kind.type}
                </Badge>
              ))}
              {childElements.length > 6 && (
                <span className="text-xs text-ink-muted">+{childElements.length - 6} more</span>
              )}
            </div>
          )}
        </div>
      )}
    </Paper>
  )
}

// -----------------------------------------------------------------------------
// 9. EmbedWeb Block (YouTube / Figma / GitHub / Generic URL with Safe Iframe Toggle)
// -----------------------------------------------------------------------------

function detectWebProvider(url: string): WebEmbedProvider {
  const lower = url.toLowerCase()
  if (lower.includes("youtube.com") || lower.includes("youtu.be")) return "youtube"
  if (lower.includes("vimeo.com")) return "vimeo"
  if (lower.includes("figma.com")) return "figma"
  if (lower.includes("github.com")) return "github"
  if (lower.includes("loom.com")) return "loom"
  if (lower.includes("excalidraw.com")) return "excalidraw"
  if (lower.endsWith(".pdf")) return "pdf"
  return "generic"
}

function toSafeEmbedSrc(url: string, provider: WebEmbedProvider): string | null {
  try {
    const parsed = new URL(url.startsWith("http") ? url : `https://${url}`)
    if (provider === "youtube") {
      if (parsed.hostname.includes("youtu.be")) {
        const id = parsed.pathname.slice(1)
        return id ? `https://www.youtube.com/embed/${encodeURIComponent(id)}` : null
      }
      const id = parsed.searchParams.get("v")
      return id ? `https://www.youtube.com/embed/${encodeURIComponent(id)}` : parsed.href
    }
    if (provider === "figma") {
      return `https://www.figma.com/embed?embed_host=looseleaf&url=${encodeURIComponent(parsed.href)}`
    }
    if (provider === "vimeo") {
      const id = parsed.pathname.replace(/\D/g, "")
      return id ? `https://player.vimeo.com/video/${id}` : parsed.href
    }
    return parsed.href
  } catch {
    return null
  }
}

export function EmbedWebBlockView({
  block,
  onUpdateBlock,
}: {
  block: Block
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
}) {
  if (block.kind.type !== "embedWeb") return null
  const kind = block.kind
  const [editing, setEditing] = React.useState(!kind.url)
  const [showIframe, setShowIframe] = React.useState(false)
  const [url, setUrl] = React.useState(kind.url)
  const [title, setTitle] = React.useState(kind.title)

  React.useEffect(() => {
    setUrl(kind.url)
    setTitle(kind.title)
  }, [kind.url, kind.title])

  const embedSrc = React.useMemo(
    () => (kind.url ? toSafeEmbedSrc(kind.url, kind.provider) : null),
    [kind.provider, kind.url],
  )

  const handleSave = (e: React.FormEvent) => {
    e.preventDefault()
    const clean = url.trim()
    const provider = detectWebProvider(clean)
    onUpdateBlock(
      {
        kind: {
          type: "embedWeb",
          url: clean,
          provider,
          title: title.trim() || `${provider.toUpperCase()} Embed`,
        },
      },
      true,
    )
    setEditing(false)
  }

  return (
    <Paper
      stock="card"
      tilt={false}
      data-testid={`embed-web-${block.id}`}
      className="my-2 border border-pencil-mark/60 p-3.5"
    >
      {editing ? (
        <form onSubmit={handleSave} className="flex flex-col gap-2">
          <div className="flex items-center gap-1.5 text-xs font-type text-ink-muted">
            <Icon name="globe" size={13} />
            Embed YouTube, Figma, GitHub, or Web URL
          </div>
          <input
            type="url"
            required
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            placeholder="https://www.youtube.com/watch?v=... or https://github.com/..."
            className="h-8 rounded-xs border border-pencil-mark bg-paper px-2.5 font-mono text-xs text-ink outline-none focus:border-focus"
          />
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Optional embed title"
            className="h-8 rounded-xs border border-pencil-mark bg-paper px-2.5 font-hand text-sm text-ink outline-none focus:border-focus"
          />
          <div className="flex justify-end gap-1.5">
            {kind.url ? (
              <Button type="button" size="xs" variant="ghost" onClick={() => setEditing(false)}>
                Cancel
              </Button>
            ) : null}
            <Button type="submit" size="xs">
              Embed Link
            </Button>
          </div>
        </form>
      ) : (
        <div className="flex flex-col gap-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-2">
              <Badge variant="secondary" size="sm" className="uppercase">
                {kind.provider}
              </Badge>
              <a
                href={kind.url.startsWith("http") ? kind.url : `https://${kind.url}`}
                target="_blank"
                rel="noopener noreferrer"
                className="truncate font-hand text-sm font-bold text-ink-you hover:underline"
              >
                {kind.title || kind.url}
              </a>
            </div>
            <div className="flex items-center gap-1">
              {embedSrc && kind.provider !== "github" && (
                <Button
                  type="button"
                  size="xs"
                  variant={showIframe ? "secondary" : "outline"}
                  onClick={() => setShowIframe((v) => !v)}
                >
                  <Icon name={showIframe ? "eye-off" : "play"} size={12} />
                  {showIframe ? "Hide Preview" : "Live Preview"}
                </Button>
              )}
              <Button
                type="button"
                size="icon-xs"
                variant="ghost"
                title="Edit URL"
                onClick={() => setEditing(true)}
              >
                <Icon name="pencil" size={12} />
              </Button>
              <Button type="button" size="icon-xs" variant="ghost" asChild>
                <a
                  href={kind.url.startsWith("http") ? kind.url : `https://${kind.url}`}
                  target="_blank"
                  rel="noopener noreferrer"
                  title="Open URL"
                >
                  <Icon name="external-link" size={12} />
                </a>
              </Button>
            </div>
          </div>

          <div className="truncate font-mono text-xs text-ink-muted">{kind.url}</div>

          {showIframe && embedSrc && (
            <div className="overflow-hidden rounded-xs border border-pencil-mark/60 bg-paper">
              <iframe
                src={embedSrc}
                title={kind.title || "Embedded web content"}
                sandbox="allow-scripts allow-same-origin allow-presentation"
                loading="lazy"
                className="h-72 w-full border-0"
              />
            </div>
          )}
        </div>
      )}
    </Paper>
  )
}

// -----------------------------------------------------------------------------
// 10. NoteContainer Block (Tactile Paper Card Section + Note Slicer)
// -----------------------------------------------------------------------------

const NOTE_STOCKS: readonly PaperStock[] = [
  "card",
  "paper",
  "index-card",
  "pad",
  "dot-grid",
  "graph",
  "sticky-yellow",
  "parchment",
]

export function NoteContainerBlockView({
  block,
  children,
  onUpdateBlock,
  onSplitNote,
}: {
  block: Block
  children: React.ReactNode
  onUpdateBlock: (patch: { kind?: BlockKind }, immediate?: boolean) => void
  onSplitNote: () => void
}) {
  if (block.kind.type !== "noteContainer") return null
  const kind = block.kind
  const [title, setTitle] = React.useState(kind.title ?? "")
  const composingRef = React.useRef(false)

  React.useEffect(() => {
    if (!composingRef.current) setTitle(kind.title ?? "")
  }, [kind.title])

  return (
    <Paper
      stock={kind.paperStock ?? "card"}
      tilt={false}
      data-testid={`note-container-${block.id}`}
      className="my-3 border border-pencil-mark/60 px-4 py-3.5"
    >
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2 border-b border-line-soft/70 pb-2">
        <div className="flex min-w-0 flex-1 items-center gap-2">
          <Icon name="book-open" size={15} className="shrink-0 text-marker" />
          <input
            type="text"
            value={title}
            placeholder="Note Card Title..."
            onCompositionStart={() => {
              composingRef.current = true
            }}
            onCompositionEnd={(e) => {
              composingRef.current = false
              const val = e.currentTarget.value
              setTitle(val)
              onUpdateBlock({ kind: { ...kind, title: val || null } }, true)
            }}
            onChange={(e) => {
              const val = e.target.value
              setTitle(val)
              if (!composingRef.current) {
                onUpdateBlock({ kind: { ...kind, title: val || null } }, false)
              }
            }}
            onBlur={() => {
              if (!composingRef.current) {
                onUpdateBlock({ kind: { ...kind, title: title || null } }, true)
              }
            }}
            className="w-full min-w-0 bg-transparent font-script text-xl font-bold text-ink placeholder:text-pencil-text/50 focus:outline-none"
          />
        </div>

        <div className="flex items-center gap-1.5">
          <select
            aria-label="Note paper stock"
            value={kind.paperStock ?? "card"}
            onChange={(e) =>
              onUpdateBlock(
                { kind: { ...kind, paperStock: e.target.value as PaperStock } },
                true,
              )
            }
            className="rounded-xs border border-pencil-mark/50 bg-paper px-1.5 py-0.5 font-type text-xs text-ink"
          >
            {NOTE_STOCKS.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
          <Button
            type="button"
            size="xs"
            variant="ghost"
            title="Note Slicer: Split following blocks into a new Note Container"
            onClick={onSplitNote}
          >
            <Icon name="arrow-down" size={12} />
            Slice
          </Button>
        </div>
      </div>

      <div className="space-y-1">{children}</div>
    </Paper>
  )
}
