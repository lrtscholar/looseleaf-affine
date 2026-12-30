import * as React from "react"
import type {
  ConnectorMode,
  DatabaseModel,
  DocSummary,
  FramePreset,
  MindmapLayout,
  MindmapStyle,
  PenKind,
  ShapeStyle,
  ShapeType,
  StickyColor,
} from "@/api/types"
import { Icon, type IconName } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import {
  FRAME_PRESETS,
  HIGHLIGHTER_SWATCHES,
  INK_SWATCHES,
  STICKY_COLORS,
  type EdgelessTool,
  type ToolDefaults,
} from "@/features/edgeless/types"
import { cn } from "@/lib/utils"

interface EdgelessToolbarProps {
  activeTool: EdgelessTool
  defaults: ToolDefaults
  canUndo: boolean
  canRedo: boolean
  databases: Record<string, DatabaseModel>
  allDocs: readonly DocSummary[]
  onSelectTool: (tool: EdgelessTool) => void
  onUpdateDefaults: (patch: Partial<ToolDefaults>) => void
  onUndo: () => void
  onRedo: () => void
  onStartPresentation: () => void
  onExportSvg: () => void
  onExportPng: () => void
  onOpenMindmapImport: () => void
  onUploadImage: (file: File) => void
  onEmbedDatabase: (databaseId?: string) => void
  onEmbedLinkedDoc: (docId: string) => void
  onCreateAndEmbedDoc: () => void
}

const SHAPE_CHOICES: readonly { id: ShapeType; label: string; icon: IconName }[] = [
  { id: "rect", label: "Rectangle", icon: "square" },
  { id: "roundedRect", label: "Rounded", icon: "frame" },
  { id: "ellipse", label: "Ellipse", icon: "circle" },
  { id: "diamond", label: "Diamond", icon: "sparkles" },
  { id: "triangle", label: "Triangle", icon: "play" },
]

const CONNECTOR_CHOICES: readonly { id: ConnectorMode; label: string }[] = [
  { id: "curve", label: "Curved" },
  { id: "orthogonal", label: "Elbowed" },
  { id: "straight", label: "Straight" },
]

const PEN_CHOICES: readonly { id: PenKind; label: string }[] = [
  { id: "felt", label: "Felt Tip" },
  { id: "graphite", label: "Graphite" },
  { id: "marker", label: "Marker" },
]

export function EdgelessToolbar({
  activeTool,
  defaults,
  canUndo,
  canRedo,
  databases,
  allDocs,
  onSelectTool,
  onUpdateDefaults,
  onUndo,
  onRedo,
  onStartPresentation,
  onExportSvg,
  onExportPng,
  onOpenMindmapImport,
  onUploadImage,
  onEmbedDatabase,
  onEmbedLinkedDoc,
  onCreateAndEmbedDoc,
}: EdgelessToolbarProps) {
  const [openPopover, setOpenPopover] = React.useState<
    "sticky" | "shape" | "connector" | "brush" | "highlighter" | "mindmap" | "frame" | "insert" | null
  >(null)
  const imageInputRef = React.useRef<HTMLInputElement>(null)

  const toolBtnClass = (active: boolean) =>
    cn(
      "relative flex size-8 shrink-0 items-center justify-center rounded-md transition-colors",
      active
        ? "bg-marker text-primary-foreground shadow-xs"
        : "text-ink hover:bg-paper-shade",
    )

  const dbList = Object.values(databases)

  return (
    <div
      className="pointer-events-auto absolute bottom-3 left-1/2 z-30 max-w-[calc(100%-1.5rem)] -translate-x-1/2"
      onPointerDown={(e) => e.stopPropagation()}
    >
      <Paper
        data-testid="edgeless-toolbar"
        stock="slip"
        tilt={false}
        shadow="paper"
        className="flex max-w-full flex-nowrap items-center gap-0.5 overflow-x-auto rounded-xl border border-pencil-mark/70 px-1.5 py-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        {/* Select (V) */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="tool-select"
              aria-label="Select tool (V)"
              aria-pressed={activeTool === "select"}
              onClick={() => {
                onSelectTool("select")
                setOpenPopover(null)
              }}
              className={toolBtnClass(activeTool === "select")}
            >
              <Icon name="arrow-up-right" size={16} className="-scale-x-100" />
            </button>
          </TooltipTrigger>
          <TooltipContent>Select / Marquee (V)</TooltipContent>
        </Tooltip>

        {/* Hand / Pan (H) */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="tool-hand"
              aria-label="Hand pan tool (H)"
              aria-pressed={activeTool === "hand"}
              onClick={() => {
                onSelectTool("hand")
                setOpenPopover(null)
              }}
              className={toolBtnClass(activeTool === "hand")}
            >
              <Icon name="arrow-up-down" size={16} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Hand / Pan (H or Space)</TooltipContent>
        </Tooltip>

        <div className="mx-0.5 h-5 w-px shrink-0 bg-pencil-mark/40" />

        {/* Note Card (N) */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="tool-note"
              aria-label="Place Note Card (N)"
              aria-pressed={activeTool === "note"}
              onClick={() => {
                onSelectTool("note")
                setOpenPopover(null)
              }}
              className={toolBtnClass(activeTool === "note")}
            >
              <Icon name="file-text" size={16} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Note Card (N)</TooltipContent>
        </Tooltip>

        {/* Sticky Note (5 colors) */}
        <Popover
          open={openPopover === "sticky"}
          onOpenChange={(o) => setOpenPopover(o ? "sticky" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-sticky"
                  aria-label="Sticky Note"
                  aria-pressed={activeTool === "sticky"}
                  onClick={() => onSelectTool("sticky")}
                  className={toolBtnClass(activeTool === "sticky")}
                >
                  <Icon name="bookmark" size={16} />
                  <span
                    className="absolute right-1 bottom-1 size-2 rounded-full border border-ink/40"
                    style={{ backgroundColor: `var(--ll-sticky-${defaults.stickyColor})` }}
                  />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Looseleaf Sticky Note</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-52 p-2.5">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">
              Sticky Note Color
            </div>
            <div className="flex items-center justify-between gap-1.5">
              {STICKY_COLORS.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  title={c.label}
                  data-testid={`sticky-color-${c.id}`}
                  onClick={() => {
                    onUpdateDefaults({ stickyColor: c.id as StickyColor })
                    onSelectTool("sticky")
                    setOpenPopover(null)
                  }}
                  className={cn(
                    "size-7 rounded-sm border-2 shadow-xs transition-transform hover:scale-110",
                    defaults.stickyColor === c.id ? "border-ink-you scale-110" : "border-ink/25",
                  )}
                  style={{ backgroundColor: c.cssVar }}
                />
              ))}
            </div>
          </PopoverContent>
        </Popover>

        {/* Edgeless Text (T) */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="tool-text"
              aria-label="Edgeless Text (T)"
              aria-pressed={activeTool === "text"}
              onClick={() => {
                onSelectTool("text")
                setOpenPopover(null)
              }}
              className={toolBtnClass(activeTool === "text")}
            >
              <Icon name="bold" size={16} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Edgeless Text (T)</TooltipContent>
        </Tooltip>

        {/* Shapes (S) */}
        <Popover
          open={openPopover === "shape"}
          onOpenChange={(o) => setOpenPopover(o ? "shape" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-shape"
                  aria-label="Shape tool (S)"
                  aria-pressed={activeTool === "shape"}
                  onClick={() => onSelectTool("shape")}
                  className={toolBtnClass(activeTool === "shape")}
                >
                  <Icon name="square" size={16} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Shapes (S)</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-60 p-3">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">Shape Kind</div>
            <div className="grid grid-cols-5 gap-1">
              {SHAPE_CHOICES.map((sh) => (
                <button
                  key={sh.id}
                  type="button"
                  title={sh.label}
                  data-testid={`shape-choice-${sh.id}`}
                  onClick={() => {
                    onUpdateDefaults({ shapeType: sh.id })
                    onSelectTool("shape")
                  }}
                  className={cn(
                    "flex flex-col items-center gap-0.5 rounded p-1.5 text-[10px] transition-colors",
                    defaults.shapeType === sh.id
                      ? "bg-accent font-bold text-ink"
                      : "text-ink-soft hover:bg-paper-shade",
                  )}
                >
                  <Icon name={sh.icon} size={15} />
                </button>
              ))}
            </div>
            <div className="mt-2.5 flex items-center justify-between gap-1 border-t border-pencil-mark/30 pt-2">
              <span className="font-hand text-xs text-ink-muted">Style:</span>
              <div className="flex gap-1">
                {(["scribbled", "general"] as ShapeStyle[]).map((st) => (
                  <button
                    key={st}
                    type="button"
                    onClick={() => onUpdateDefaults({ shapeStyle: st })}
                    className={cn(
                      "rounded px-2 py-0.5 font-hand text-xs capitalize transition-colors",
                      defaults.shapeStyle === st
                        ? "bg-marker font-bold text-primary-foreground"
                        : "bg-paper-shade text-ink",
                    )}
                  >
                    {st}
                  </button>
                ))}
              </div>
            </div>
          </PopoverContent>
        </Popover>

        {/* Smart Connectors (C) */}
        <Popover
          open={openPopover === "connector"}
          onOpenChange={(o) => setOpenPopover(o ? "connector" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-connector"
                  aria-label="Connector tool (C)"
                  aria-pressed={activeTool === "connector"}
                  onClick={() => onSelectTool("connector")}
                  className={toolBtnClass(activeTool === "connector")}
                >
                  <Icon name="trending-up" size={16} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Smart Connector (C)</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-56 p-3">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">
              Connector Routing
            </div>
            <div className="grid grid-cols-3 gap-1">
              {CONNECTOR_CHOICES.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => {
                    onUpdateDefaults({ connectorMode: m.id })
                    onSelectTool("connector")
                  }}
                  className={cn(
                    "rounded px-2 py-1 font-hand text-xs transition-colors",
                    defaults.connectorMode === m.id
                      ? "bg-marker font-bold text-primary-foreground"
                      : "bg-paper-shade text-ink",
                  )}
                >
                  {m.label}
                </button>
              ))}
            </div>
            <div className="mt-2.5 flex items-center justify-between gap-1 border-t border-pencil-mark/30 pt-2">
              <span className="font-hand text-xs text-ink-muted">Line:</span>
              <button
                type="button"
                onClick={() =>
                  onUpdateDefaults({ connectorDashed: !defaults.connectorDashed })
                }
                className={cn(
                  "rounded px-2 py-0.5 font-hand text-xs",
                  defaults.connectorDashed
                    ? "bg-accent font-bold text-ink"
                    : "bg-paper-shade text-ink-soft",
                )}
              >
                {defaults.connectorDashed ? "Dashed" : "Solid"}
              </button>
            </div>
          </PopoverContent>
        </Popover>

        <div className="mx-0.5 h-5 w-px shrink-0 bg-pencil-mark/40" />

        {/* Freehand Brush / Pen (P) */}
        <Popover
          open={openPopover === "brush"}
          onOpenChange={(o) => setOpenPopover(o ? "brush" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-brush"
                  aria-label="Pen / Brush tool (P)"
                  aria-pressed={activeTool === "brush"}
                  onClick={() => onSelectTool("brush")}
                  className={toolBtnClass(activeTool === "brush")}
                >
                  <Icon name="pencil" size={16} />
                  <span
                    className="absolute right-1 bottom-1 size-2 rounded-full border border-paper"
                    style={{ backgroundColor: defaults.brushColor }}
                  />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Felt / Graphite / Marker Pen (P)</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-60 p-3">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">Pen Nib</div>
            <div className="grid grid-cols-3 gap-1">
              {PEN_CHOICES.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => {
                    onUpdateDefaults({ penKind: p.id })
                    onSelectTool("brush")
                  }}
                  className={cn(
                    "rounded px-2 py-1 font-hand text-xs",
                    defaults.penKind === p.id
                      ? "bg-marker font-bold text-primary-foreground"
                      : "bg-paper-shade text-ink",
                  )}
                >
                  {p.label}
                </button>
              ))}
            </div>
            <div className="mt-2.5 flex flex-wrap gap-1.5">
              {INK_SWATCHES.map((sw) => (
                <button
                  key={sw.id}
                  type="button"
                  title={sw.label}
                  onClick={() => onUpdateDefaults({ brushColor: sw.hex })}
                  className={cn(
                    "size-5 rounded-full border-2",
                    defaults.brushColor === sw.hex ? "border-ink-you scale-115" : "border-paper",
                  )}
                  style={{ backgroundColor: sw.hex }}
                />
              ))}
            </div>
            <div className="mt-2.5 flex items-center gap-2">
              <span className="font-hand text-xs text-ink-muted">Width</span>
              {[2, 3.5, 6, 10].map((w) => (
                <button
                  key={w}
                  type="button"
                  onClick={() => onUpdateDefaults({ brushWidth: w })}
                  className={cn(
                    "flex size-6 items-center justify-center rounded",
                    defaults.brushWidth === w ? "bg-accent" : "hover:bg-paper-shade",
                  )}
                >
                  <span
                    className="rounded-full bg-ink"
                    style={{ width: Math.min(14, w + 3), height: Math.min(14, w + 3) }}
                  />
                </button>
              ))}
            </div>
          </PopoverContent>
        </Popover>

        {/* Highlighter */}
        <Popover
          open={openPopover === "highlighter"}
          onOpenChange={(o) => setOpenPopover(o ? "highlighter" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-highlighter"
                  aria-label="Highlighter tool"
                  aria-pressed={activeTool === "highlighter"}
                  onClick={() => onSelectTool("highlighter")}
                  className={toolBtnClass(activeTool === "highlighter")}
                >
                  <Icon name="sparkles" size={16} />
                  <span
                    className="absolute right-1 bottom-1 size-2 rounded-full border border-ink/40"
                    style={{ backgroundColor: defaults.highlighterColor }}
                  />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Translucent Highlighter</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-52 p-3">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">
              Highlighter Ink
            </div>
            <div className="flex items-center gap-2">
              {HIGHLIGHTER_SWATCHES.map((sw) => (
                <button
                  key={sw.id}
                  type="button"
                  title={sw.label}
                  onClick={() => {
                    onUpdateDefaults({ highlighterColor: sw.hex })
                    onSelectTool("highlighter")
                  }}
                  className={cn(
                    "size-6 rounded-full border-2",
                    defaults.highlighterColor === sw.hex
                      ? "border-ink-you scale-115"
                      : "border-ink/20",
                  )}
                  style={{ backgroundColor: sw.hex }}
                />
              ))}
            </div>
            <div className="mt-2.5 flex items-center gap-2">
              <span className="font-hand text-xs text-ink-muted">Tip</span>
              {[12, 18, 26].map((w) => (
                <button
                  key={w}
                  type="button"
                  onClick={() => onUpdateDefaults({ highlighterWidth: w })}
                  className={cn(
                    "rounded px-2 py-0.5 font-mono text-[11px]",
                    defaults.highlighterWidth === w
                      ? "bg-accent font-bold text-ink"
                      : "bg-paper-shade text-ink-soft",
                  )}
                >
                  {w}px
                </button>
              ))}
            </div>
          </PopoverContent>
        </Popover>

        {/* Vector Eraser (E) */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="tool-eraser"
              aria-label="Vector Eraser (E)"
              aria-pressed={activeTool === "eraser"}
              onClick={() => {
                onSelectTool("eraser")
                setOpenPopover(null)
              }}
              className={toolBtnClass(activeTool === "eraser")}
            >
              <Icon name="slash" size={16} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Vector Stroke Eraser (E)</TooltipContent>
        </Tooltip>

        <div className="mx-0.5 h-5 w-px shrink-0 bg-pencil-mark/40" />

        {/* Mindmap (M) */}
        <Popover
          open={openPopover === "mindmap"}
          onOpenChange={(o) => setOpenPopover(o ? "mindmap" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-mindmap"
                  aria-label="Mindmap tool (M)"
                  aria-pressed={activeTool === "mindmap"}
                  onClick={() => onSelectTool("mindmap")}
                  className={toolBtnClass(activeTool === "mindmap")}
                >
                  <Icon name="git-branch" size={16} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Interactive Mindmap (M)</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-60 p-3">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">
              Mindmap Layout
            </div>
            <div className="grid grid-cols-3 gap-1">
              {(["balanced", "right", "left"] as MindmapLayout[]).map((l) => (
                <button
                  key={l}
                  type="button"
                  onClick={() => {
                    onUpdateDefaults({ mindmapLayout: l })
                    onSelectTool("mindmap")
                  }}
                  className={cn(
                    "rounded px-2 py-1 font-hand text-xs capitalize",
                    defaults.mindmapLayout === l
                      ? "bg-marker font-bold text-primary-foreground"
                      : "bg-paper-shade text-ink",
                  )}
                >
                  {l}
                </button>
              ))}
            </div>
            <div className="mt-2 grid grid-cols-4 gap-1">
              {(["one", "two", "three", "four"] as MindmapStyle[]).map((st, idx) => (
                <button
                  key={st}
                  type="button"
                  onClick={() => onUpdateDefaults({ mindmapStyle: st })}
                  className={cn(
                    "rounded px-1.5 py-1 font-hand text-[11px]",
                    defaults.mindmapStyle === st
                      ? "bg-accent font-bold text-ink"
                      : "bg-paper-shade text-ink-soft",
                  )}
                >
                  S{idx + 1}
                </button>
              ))}
            </div>
            <button
              type="button"
              data-testid="btn-import-mindmap"
              onClick={() => {
                setOpenPopover(null)
                onOpenMindmapImport()
              }}
              className="mt-2.5 flex w-full items-center justify-center gap-1.5 rounded border border-pencil-mark/60 bg-paper px-2.5 py-1.5 font-hand text-xs font-bold text-ink hover:bg-accent"
            >
              <Icon name="upload" size={13} />
              <span>Import Outline / XMind</span>
            </button>
          </PopoverContent>
        </Popover>

        {/* Frame Artboard (F) */}
        <Popover
          open={openPopover === "frame"}
          onOpenChange={(o) => setOpenPopover(o ? "frame" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-frame"
                  aria-label="Frame tool (F)"
                  aria-pressed={activeTool === "frame"}
                  onClick={() => onSelectTool("frame")}
                  className={toolBtnClass(activeTool === "frame")}
                >
                  <Icon name="frame" size={16} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Slide / Artboard Frame (F)</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-56 p-2.5">
            <div className="mb-1.5 font-hand text-xs font-bold text-ink-muted">
              Frame Preset (click canvas to place)
            </div>
            <div className="grid gap-1">
              {FRAME_PRESETS.map((fp) => (
                <button
                  key={fp.id}
                  type="button"
                  onClick={() => {
                    onUpdateDefaults({ framePreset: fp.id as FramePreset })
                    onSelectTool("frame")
                    setOpenPopover(null)
                  }}
                  className={cn(
                    "flex items-center justify-between rounded px-2 py-1 text-left font-hand text-xs",
                    defaults.framePreset === fp.id
                      ? "bg-accent font-bold text-ink"
                      : "text-ink-soft hover:bg-paper-shade",
                  )}
                >
                  <span>{fp.label}</span>
                  <span className="font-mono text-[10px] opacity-70">
                    {fp.w}×{fp.h}
                  </span>
                </button>
              ))}
            </div>
          </PopoverContent>
        </Popover>

        {/* Insert Media / Embedded Database / Doc */}
        <Popover
          open={openPopover === "insert"}
          onOpenChange={(o) => setOpenPopover(o ? "insert" : null)}
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="tool-insert-media"
                  aria-label="Insert Media, Database, or Doc"
                  className={toolBtnClass(openPopover === "insert")}
                >
                  <Icon name="image" size={16} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Insert Image / Database / Doc</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-60 p-2.5">
            <div className="grid gap-1">
              <button
                type="button"
                onClick={() => {
                  imageInputRef.current?.click()
                  setOpenPopover(null)
                }}
                className="flex items-center gap-2 rounded px-2 py-1.5 text-left font-hand text-sm text-ink hover:bg-paper-shade"
              >
                <Icon name="image" size={14} className="text-ink-you" />
                <span>Add Image / Photo</span>
              </button>

              <button
                type="button"
                onClick={() => {
                  onEmbedDatabase(undefined)
                  setOpenPopover(null)
                }}
                className="flex items-center gap-2 rounded px-2 py-1.5 text-left font-hand text-sm text-ink hover:bg-paper-shade"
              >
                <Icon name="table" size={14} className="text-green" />
                <span>New Embedded Database</span>
              </button>

              <button
                type="button"
                onClick={() => {
                  onCreateAndEmbedDoc()
                  setOpenPopover(null)
                }}
                className="flex items-center gap-2 rounded px-2 py-1.5 text-left font-hand text-sm text-ink hover:bg-paper-shade"
              >
                <Icon name="file-plus" size={14} className="text-marker" />
                <span>New Linked Doc Card</span>
              </button>

              {dbList.length > 0 && (
                <div className="mt-1 border-t border-pencil-mark/30 pt-1">
                  <div className="px-2 py-0.5 font-hand text-[11px] font-bold text-ink-muted">
                    Embed Existing Database
                  </div>
                  {dbList.slice(0, 4).map((db) => (
                    <button
                      key={db.id}
                      type="button"
                      onClick={() => {
                        onEmbedDatabase(db.id)
                        setOpenPopover(null)
                      }}
                      className="flex w-full items-center gap-1.5 truncate rounded px-2 py-1 text-left font-hand text-xs text-ink-soft hover:bg-paper-shade"
                    >
                      <Icon name="table" size={12} />
                      <span className="truncate">{db.title}</span>
                    </button>
                  ))}
                </div>
              )}

              {allDocs.length > 0 && (
                <div className="mt-1 border-t border-pencil-mark/30 pt-1">
                  <div className="px-2 py-0.5 font-hand text-[11px] font-bold text-ink-muted">
                    Embed Linked Doc Card
                  </div>
                  {allDocs.slice(0, 4).map((d) => (
                    <button
                      key={d.id}
                      type="button"
                      onClick={() => {
                        onEmbedLinkedDoc(d.id)
                        setOpenPopover(null)
                      }}
                      className="flex w-full items-center gap-1.5 truncate rounded px-2 py-1 text-left font-hand text-xs text-ink-soft hover:bg-paper-shade"
                    >
                      <Icon name="file-plus" size={12} />
                      <span className="truncate">{d.title}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          </PopoverContent>
        </Popover>
        <input
          ref={imageInputRef}
          type="file"
          accept="image/*"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0]
            if (file) onUploadImage(file)
            e.target.value = ""
          }}
        />

        <div className="mx-0.5 h-5 w-px shrink-0 bg-pencil-mark/40" />

        {/* Undo / Redo */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-edgeless-undo"
              aria-label="Undo"
              disabled={!canUndo}
              onClick={onUndo}
              className="flex size-8 shrink-0 items-center justify-center rounded-md text-ink transition-colors hover:bg-paper-shade disabled:opacity-35"
            >
              <Icon name="undo-2" size={15} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Undo (⌘Z)</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-edgeless-redo"
              aria-label="Redo"
              disabled={!canRedo}
              onClick={onRedo}
              className="flex size-8 shrink-0 items-center justify-center rounded-md text-ink transition-colors hover:bg-paper-shade disabled:opacity-35"
            >
              <Icon name="redo-2" size={15} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Redo (⇧⌘Z)</TooltipContent>
        </Tooltip>

        <div className="mx-0.5 h-5 w-px shrink-0 bg-pencil-mark/40" />

        {/* Presentation / Slide Mode */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-presentation"
              aria-label="Start Presentation Mode"
              onClick={onStartPresentation}
              className="flex h-8 shrink-0 items-center gap-1 rounded-md bg-accent px-2 font-hand text-xs font-bold text-ink transition-colors hover:brightness-95"
            >
              <Icon name="play" size={14} />
              <span className="hidden md:inline">Present</span>
            </button>
          </TooltipTrigger>
          <TooltipContent>Presentation / Slide Mode</TooltipContent>
        </Tooltip>

        {/* Export SVG */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-export-svg"
              aria-label="Export Canvas as SVG"
              onClick={onExportSvg}
              className="flex size-8 shrink-0 items-center justify-center rounded-md text-ink transition-colors hover:bg-paper-shade"
            >
              <Icon name="download" size={15} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Export Canvas SVG</TooltipContent>
        </Tooltip>

        {/* Export PNG */}
        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-export-png"
              aria-label="Export Canvas as PNG"
              onClick={onExportPng}
              className="flex size-8 shrink-0 items-center justify-center rounded-md text-ink transition-colors hover:bg-paper-shade"
            >
              <Icon name="camera" size={15} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Export Canvas PNG</TooltipContent>
        </Tooltip>
      </Paper>
    </div>
  )
}
