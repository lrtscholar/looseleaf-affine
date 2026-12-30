import * as React from "react"
import type { MindmapLayout, MindmapNode, MindmapStyle } from "@/api/types"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Icon } from "@/components/ui/icon"
import {
  countMindmapNodes,
  parseOutlineToMindmap,
  parseXmindOrOutlineFile,
} from "@/features/edgeless/mindmap-layout"

interface MindmapImportDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  hasSelectedMindmap: boolean
  defaultLayout: MindmapLayout
  defaultStyle: MindmapStyle
  onImport: (opts: {
    root: MindmapNode
    layout: MindmapLayout
    style: MindmapStyle
    replaceSelected: boolean
  }) => void
}

const SAMPLE_OUTLINE = `# Product Launch Plan
- Research & Discovery
  - User Interviews
  - Competitor Audit
- Engineering
  - Local SQLite Engine
  - Whiteboard Interactions
- Launch Day
  - Release Notes
  - Demo Video`

export function MindmapImportDialog({
  open,
  onOpenChange,
  hasSelectedMindmap,
  defaultLayout,
  defaultStyle,
  onImport,
}: MindmapImportDialogProps) {
  const [outlineText, setOutlineText] = React.useState(SAMPLE_OUTLINE)
  const [layout, setLayout] = React.useState<MindmapLayout>(defaultLayout)
  const [style, setStyle] = React.useState<MindmapStyle>(defaultStyle)
  const [replaceSelected, setReplaceSelected] = React.useState(hasSelectedMindmap)
  const [fileError, setFileError] = React.useState<string | null>(null)
  const [parsedFromFile, setParsedFromFile] = React.useState<MindmapNode | null>(null)
  const [loadedFilename, setLoadedFilename] = React.useState<string | null>(null)
  const fileInputRef = React.useRef<HTMLInputElement>(null)

  React.useEffect(() => {
    if (open) {
      setLayout(defaultLayout)
      setStyle(defaultStyle)
      setReplaceSelected(hasSelectedMindmap)
      setFileError(null)
      setParsedFromFile(null)
      setLoadedFilename(null)
    }
  }, [open, defaultLayout, defaultStyle, hasSelectedMindmap])

  const previewTree = React.useMemo(() => {
    if (parsedFromFile) return parsedFromFile
    return parseOutlineToMindmap(outlineText)
  }, [parsedFromFile, outlineText])

  const nodeCount = React.useMemo(() => countMindmapNodes(previewTree), [previewTree])

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0]
    if (!file) return
    setFileError(null)
    try {
      const tree = await parseXmindOrOutlineFile(file)
      setParsedFromFile(tree)
      setLoadedFilename(file.name)
    } catch (err) {
      setFileError(err instanceof Error ? err.message : "Failed to parse mindmap file")
      setParsedFromFile(null)
      setLoadedFilename(null)
    }
    e.target.value = ""
  }

  const handleSubmit = () => {
    onImport({
      root: previewTree,
      layout,
      style,
      replaceSelected: hasSelectedMindmap && replaceSelected,
    })
    onOpenChange(false)
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent stock="paper" tape="top" className="max-w-xl" data-testid="mindmap-import-dialog">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 font-script text-2xl">
            <Icon name="git-branch" size={20} className="text-ink-you" />
            <span>Import Outline or XMind</span>
          </DialogTitle>
          <DialogDescription>
            Paste an indented Markdown / bullet outline or upload an <code>.xmind</code>,{" "}
            <code>.md</code>, or <code>.txt</code> file to generate a structured Looseleaf mindmap.
          </DialogDescription>
        </DialogHeader>

        <div className="grid gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => fileInputRef.current?.click()}
              >
                <Icon name="upload" size={14} />
                <span>Upload .xmind / .md</span>
              </Button>
              <input
                ref={fileInputRef}
                type="file"
                accept=".xmind,.md,.txt,.json"
                className="hidden"
                onChange={handleFileChange}
              />
              {loadedFilename && (
                <span className="inline-flex items-center gap-1 rounded bg-paper-shade px-2 py-0.5 text-xs text-ink">
                  <Icon name="file-text" size={12} />
                  {loadedFilename}
                  <button
                    type="button"
                    className="ml-1 hover:text-red"
                    onClick={() => {
                      setParsedFromFile(null)
                      setLoadedFilename(null)
                    }}
                  >
                    <Icon name="x" size={11} />
                  </button>
                </span>
              )}
            </div>
            <span className="font-mono text-xs text-ink-muted">
              {nodeCount} {nodeCount === 1 ? "node" : "nodes"} ready
            </span>
          </div>

          {fileError && (
            <p className="rounded border border-red/40 bg-red/10 px-2.5 py-1.5 text-xs text-red">
              {fileError}
            </p>
          )}

          {!parsedFromFile && (
            <textarea
              data-testid="mindmap-import-textarea"
              value={outlineText}
              onChange={(e) => setOutlineText(e.target.value)}
              rows={8}
              placeholder={"# Central Topic\n- Branch A\n  - Sub-item\n- Branch B"}
              className="w-full resize-y rounded border border-pencil-mark bg-slip p-3 font-mono text-xs leading-relaxed text-ink focus:border-ink-you focus:outline-none"
            />
          )}

          <div className="flex flex-wrap items-center gap-4 pt-1 text-sm">
            <label className="flex items-center gap-1.5">
              <span className="text-ink-muted">Layout:</span>
              <select
                value={layout}
                onChange={(e) => setLayout(e.target.value as MindmapLayout)}
                className="rounded border border-pencil-mark bg-slip px-2 py-1 text-xs text-ink"
              >
                <option value="balanced">Balanced</option>
                <option value="right">Right</option>
                <option value="left">Left</option>
              </select>
            </label>

            <label className="flex items-center gap-1.5">
              <span className="text-ink-muted">Style:</span>
              <select
                value={style}
                onChange={(e) => setStyle(e.target.value as MindmapStyle)}
                className="rounded border border-pencil-mark bg-slip px-2 py-1 text-xs text-ink"
              >
                <option value="one">Style 1 (Organic)</option>
                <option value="two">Style 2 (Elbow Blue)</option>
                <option value="three">Style 3 (Forest Curve)</option>
                <option value="four">Style 4 (Zine Elbow)</option>
              </select>
            </label>

            {hasSelectedMindmap && (
              <label className="flex cursor-pointer items-center gap-1.5 text-xs text-ink">
                <input
                  type="checkbox"
                  checked={replaceSelected}
                  onChange={(e) => setReplaceSelected(e.target.checked)}
                />
                <span>Replace selected mindmap</span>
              </label>
            )}
          </div>
        </div>

        <DialogFooter>
          <Button type="button" variant="outline" size="sm" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button
            type="button"
            size="sm"
            data-testid="mindmap-import-confirm"
            onClick={handleSubmit}
          >
            <Icon name="check" size={14} />
            <span>{hasSelectedMindmap && replaceSelected ? "Update Mindmap" : "Insert Mindmap"}</span>
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
