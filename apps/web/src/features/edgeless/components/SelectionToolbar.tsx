import * as React from "react"
import type {
  CanvasAlignment,
  ConnectorMode,
  EdgelessElement,
  FontFamily,
  MindmapLayout,
  MindmapStyle,
  PaperStock,
  PointStyle,
  ShapeStyle,
  StickyColor,
  TextAlign,
  Viewport,
  XYWH,
  ZOrderAction,
} from "@/api/types"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { clamp } from "@/features/edgeless/geometry"
import {
  FILL_SWATCHES,
  INK_SWATCHES,
  NOTE_STOCK_OPTIONS,
  STICKY_COLORS,
} from "@/features/edgeless/types"
import { cn } from "@/lib/utils"

interface SelectionToolbarProps {
  selectedElements: readonly EdgelessElement[]
  selectionBounds: XYWH
  viewport: Viewport
  stageSize: { w: number; h: number }
  onMutateElement: (
    elementId: string,
    updater: (el: EdgelessElement) => EdgelessElement,
  ) => void
  onGroup: () => void
  onUngroup: (groupId: string) => void
  onAlign: (alignment: CanvasAlignment) => void
  onReorder: (action: ZOrderAction) => void
  onToggleLock: () => void
  onDuplicate: () => void
  onDelete: () => void
  onMindmapAddChild: (elementId: string) => void
  onMindmapAddSibling: (elementId: string) => void
  onMindmapAutoLayout: (elementId: string) => void
  onOpenMindmapImport: () => void
  onRouteConnector: (elementId: string) => void
  onStartEditLabel: (elementId: string) => void
  onInsertFramePortal: (frameId: string) => void
  onExportFrameSvg: (frameId: string) => void
}

const ALIGN_ACTIONS: readonly { id: CanvasAlignment; label: string }[] = [
  { id: "left", label: "Align Left" },
  { id: "centerH", label: "Align Center (H)" },
  { id: "right", label: "Align Right" },
  { id: "top", label: "Align Top" },
  { id: "centerV", label: "Align Middle (V)" },
  { id: "bottom", label: "Align Bottom" },
  { id: "distributeH", label: "Distribute Horizontally" },
  { id: "distributeV", label: "Distribute Vertically" },
]

const Z_ACTIONS: readonly { id: ZOrderAction; label: string }[] = [
  { id: "bringToFront", label: "Bring to Front" },
  { id: "bringForward", label: "Bring Forward" },
  { id: "sendBackward", label: "Send Backward" },
  { id: "sendToBack", label: "Send to Back" },
]

const POINT_STYLES: readonly PointStyle[] = ["none", "arrow", "triangle", "diamond", "circle"]

export function SelectionToolbar({
  selectedElements,
  selectionBounds,
  viewport,
  stageSize,
  onMutateElement,
  onGroup,
  onUngroup,
  onAlign,
  onReorder,
  onToggleLock,
  onDuplicate,
  onDelete,
  onMindmapAddChild,
  onMindmapAddSibling,
  onMindmapAutoLayout,
  onOpenMindmapImport,
  onRouteConnector,
  onStartEditLabel,
  onInsertFramePortal,
  onExportFrameSvg,
}: SelectionToolbarProps) {
  if (selectedElements.length === 0) return null

  const single = selectedElements.length === 1 ? selectedElements[0] : null
  const allLocked = selectedElements.every((e) => e.locked)
  const canUngroup = single?.kind.type === "group"

  const screenCx = (selectionBounds.x + selectionBounds.w * 0.5 - viewport.x) * viewport.zoom
  const screenTop = (selectionBounds.y - viewport.y) * viewport.zoom
  const left = clamp(screenCx, 220, Math.max(220, stageSize.w - 220))
  const top = clamp(screenTop - 60, 14, Math.max(14, stageSize.h - 140))

  return (
    <div
      data-testid="edgeless-selection-toolbar"
      className="pointer-events-auto absolute z-30 -translate-x-1/2"
      style={{ left, top }}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <Paper
        stock="slip"
        tilt={false}
        shadow="lift"
        className="flex flex-wrap items-center gap-1 rounded-lg border border-pencil-mark/70 px-2 py-1"
      >
        {/* ---- SHAPE CONTROLS ---- */}
        {single && single.kind.type === "shape" && (
          <>
            <Popover>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  title="Shape Fill Color"
                  className="flex h-7 items-center gap-1 rounded px-1.5 font-hand text-xs text-ink hover:bg-paper-shade"
                >
                  <span
                    className="size-4 rounded-xs border border-ink/40"
                    style={{ backgroundColor: single.kind.fill ?? "transparent" }}
                  />
                  <span>Fill</span>
                </button>
              </PopoverTrigger>
              <PopoverContent side="top" className="w-52 p-2">
                <div className="flex flex-wrap gap-1.5">
                  {FILL_SWATCHES.map((sw) => (
                    <button
                      key={sw.id}
                      type="button"
                      title={sw.label}
                      onClick={() =>
                        onMutateElement(single.id, (el) =>
                          el.kind.type === "shape"
                            ? { ...el, kind: { ...el.kind, fill: sw.value } }
                            : el,
                        )
                      }
                      className={cn(
                        "size-6 rounded-xs border-2",
                        single.kind.type === "shape" && single.kind.fill === sw.value
                          ? "border-ink-you"
                          : "border-pencil-mark/50",
                      )}
                      style={{
                        backgroundColor: sw.value ?? "transparent",
                        backgroundImage:
                          sw.value === null
                            ? "linear-gradient(135deg, transparent 45%, var(--ll-red) 45%, var(--ll-red) 55%, transparent 55%)"
                            : undefined,
                      }}
                    />
                  ))}
                </div>
              </PopoverContent>
            </Popover>

            <Popover>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  title="Shape Stroke Color"
                  className="flex h-7 items-center gap-1 rounded px-1.5 font-hand text-xs text-ink hover:bg-paper-shade"
                >
                  <span
                    className="size-4 rounded-full border-2 border-paper"
                    style={{ backgroundColor: single.kind.stroke }}
                  />
                  <span>Ink</span>
                </button>
              </PopoverTrigger>
              <PopoverContent side="top" className="w-52 p-2">
                <div className="flex flex-wrap gap-1.5">
                  {INK_SWATCHES.map((sw) => (
                    <button
                      key={sw.id}
                      type="button"
                      title={sw.label}
                      onClick={() =>
                        onMutateElement(single.id, (el) =>
                          el.kind.type === "shape"
                            ? { ...el, kind: { ...el.kind, stroke: sw.hex } }
                            : el,
                        )
                      }
                      className="size-6 rounded-full border-2 border-paper"
                      style={{ backgroundColor: sw.hex }}
                    />
                  ))}
                </div>
                <div className="mt-2 flex items-center gap-1.5 border-t border-pencil-mark/30 pt-2">
                  {[1.5, 2.2, 3.5, 5].map((w) => (
                    <button
                      key={w}
                      type="button"
                      onClick={() =>
                        onMutateElement(single.id, (el) =>
                          el.kind.type === "shape"
                            ? { ...el, kind: { ...el.kind, strokeWidth: w } }
                            : el,
                        )
                      }
                      className="rounded bg-paper-shade px-1.5 py-0.5 font-mono text-[10px] text-ink"
                    >
                      {w}px
                    </button>
                  ))}
                </div>
              </PopoverContent>
            </Popover>

            <button
              type="button"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "shape"
                    ? {
                        ...el,
                        kind: {
                          ...el.kind,
                          style: (el.kind.style === "scribbled"
                            ? "general"
                            : "scribbled") as ShapeStyle,
                        },
                      }
                    : el,
                )
              }
              className="h-7 rounded bg-accent px-2 font-hand text-xs font-bold capitalize text-ink"
            >
              {single.kind.style}
            </button>

            <button
              type="button"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "shape"
                    ? { ...el, kind: { ...el.kind, dashed: !el.kind.dashed } }
                    : el,
                )
              }
              className="h-7 rounded px-2 font-hand text-xs text-ink hover:bg-paper-shade"
            >
              {single.kind.dashed ? "Dashed" : "Solid"}
            </button>

            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- STICKY NOTE CONTROLS ---- */}
        {single && single.kind.type === "stickyNote" && (
          <>
            <div className="flex items-center gap-1 px-1">
              {STICKY_COLORS.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  title={c.label}
                  onClick={() =>
                    onMutateElement(single.id, (el) =>
                      el.kind.type === "stickyNote"
                        ? { ...el, kind: { ...el.kind, color: c.id as StickyColor } }
                        : el,
                    )
                  }
                  className={cn(
                    "size-5 rounded-xs border-2",
                    single.kind.type === "stickyNote" && single.kind.color === c.id
                      ? "border-ink-you scale-110"
                      : "border-ink/25",
                  )}
                  style={{ backgroundColor: c.cssVar }}
                />
              ))}
            </div>
            <button
              type="button"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "stickyNote"
                    ? { ...el, kind: { ...el.kind, tilted: !el.kind.tilted } }
                    : el,
                )
              }
              className={cn(
                "h-7 rounded px-2 font-hand text-xs",
                single.kind.tilted ? "bg-accent font-bold text-ink" : "text-ink-soft hover:bg-paper-shade",
              )}
            >
              Tilt
            </button>
            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- NOTE CARD CONTROLS ---- */}
        {single && single.kind.type === "noteCard" && (
          <>
            <select
              aria-label="Note Card paper stock"
              value={single.kind.stock}
              onChange={(e) => {
                const stock = e.target.value as PaperStock
                onMutateElement(single.id, (el) =>
                  el.kind.type === "noteCard" ? { ...el, kind: { ...el.kind, stock } } : el,
                )
              }}
              className="h-7 rounded border border-pencil-mark/50 bg-paper px-1.5 font-hand text-xs text-ink"
            >
              {NOTE_STOCK_OPTIONS.map((opt) => (
                <option key={opt.id} value={opt.id}>
                  {opt.label}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "noteCard"
                    ? { ...el, kind: { ...el.kind, collapsed: !el.kind.collapsed } }
                    : el,
                )
              }
              className="h-7 rounded px-2 font-hand text-xs text-ink hover:bg-paper-shade"
            >
              {single.kind.collapsed ? "Expand" : "Collapse"}
            </button>

            <button
              type="button"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "noteCard"
                    ? { ...el, kind: { ...el.kind, showInPage: !el.kind.showInPage } }
                    : el,
                )
              }
              className={cn(
                "flex h-7 items-center gap-1 rounded px-2 font-hand text-xs",
                single.kind.showInPage
                  ? "bg-accent font-bold text-ink"
                  : "text-ink-soft hover:bg-paper-shade",
              )}
            >
              <Icon name={single.kind.showInPage ? "eye" : "eye-off"} size={12} />
              <span>Page Mode</span>
            </button>

            <div className="flex items-center gap-0.5">
              {[280, 380, 520].map((w) => (
                <button
                  key={w}
                  type="button"
                  title={`Set Note Card width to ${w}px`}
                  onClick={() =>
                    onMutateElement(single.id, (el) => ({
                      ...el,
                      xywh: { ...el.xywh, w },
                    }))
                  }
                  className={cn(
                    "h-7 rounded px-1.5 font-mono text-[10px]",
                    Math.abs(single.xywh.w - w) < 20
                      ? "bg-accent font-bold text-ink"
                      : "text-ink-soft hover:bg-paper-shade",
                  )}
                >
                  {w === 280 ? "S" : w === 380 ? "M" : "L"}
                </button>
              ))}
            </div>

            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- EDGELESS TEXT CONTROLS ---- */}
        {single && single.kind.type === "edgelessText" && (
          <>
            <select
              aria-label="Text font family"
              value={single.kind.fontFamily}
              onChange={(e) => {
                const fontFamily = e.target.value as FontFamily
                onMutateElement(single.id, (el) =>
                  el.kind.type === "edgelessText"
                    ? { ...el, kind: { ...el.kind, fontFamily } }
                    : el,
                )
              }}
              className="h-7 rounded border border-pencil-mark/50 bg-paper px-1.5 font-hand text-xs text-ink"
            >
              <option value="hand">Kevin Hand</option>
              <option value="script">Kevin Script</option>
              <option value="type">Kevin Type</option>
              <option value="mono">IBM Mono</option>
              <option value="sans">Sans</option>
              <option value="serif">Serif</option>
            </select>

            <button
              type="button"
              aria-label="Decrease font size"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "edgelessText"
                    ? {
                        ...el,
                        kind: { ...el.kind, fontSize: Math.max(12, el.kind.fontSize - 2) },
                      }
                    : el,
                )
              }
              className="flex size-7 items-center justify-center rounded hover:bg-paper-shade"
            >
              <Icon name="minus" size={12} />
            </button>
            <span className="font-mono text-xs text-ink">{single.kind.fontSize}</span>
            <button
              type="button"
              aria-label="Increase font size"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "edgelessText"
                    ? {
                        ...el,
                        kind: { ...el.kind, fontSize: Math.min(72, el.kind.fontSize + 2) },
                      }
                    : el,
                )
              }
              className="flex size-7 items-center justify-center rounded hover:bg-paper-shade"
            >
              <Icon name="plus" size={12} />
            </button>

            <Popover>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  title="Text Ink Color"
                  className="flex size-7 items-center justify-center rounded hover:bg-paper-shade"
                >
                  <span
                    className="size-4 rounded-full border-2 border-paper"
                    style={{ backgroundColor: single.kind.color }}
                  />
                </button>
              </PopoverTrigger>
              <PopoverContent side="top" className="w-52 p-2">
                <div className="flex flex-wrap gap-1.5">
                  {INK_SWATCHES.map((sw) => (
                    <button
                      key={sw.id}
                      type="button"
                      title={sw.label}
                      onClick={() =>
                        onMutateElement(single.id, (el) =>
                          el.kind.type === "edgelessText"
                            ? { ...el, kind: { ...el.kind, color: sw.hex } }
                            : el,
                        )
                      }
                      className="size-6 rounded-full border-2 border-paper"
                      style={{ backgroundColor: sw.hex }}
                    />
                  ))}
                </div>
              </PopoverContent>
            </Popover>

            <div className="flex items-center gap-0.5">
              {(["left", "center", "right"] as TextAlign[]).map((al) => (
                <button
                  key={al}
                  type="button"
                  onClick={() =>
                    onMutateElement(single.id, (el) =>
                      el.kind.type === "edgelessText"
                        ? { ...el, kind: { ...el.kind, align: al } }
                        : el,
                    )
                  }
                  className={cn(
                    "rounded px-1.5 py-0.5 font-hand text-[11px] uppercase",
                    single.kind.type === "edgelessText" && single.kind.align === al
                      ? "bg-accent font-bold text-ink"
                      : "text-ink-soft hover:bg-paper-shade",
                  )}
                >
                  {al[0]}
                </button>
              ))}
            </div>

            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- CONNECTOR CONTROLS ---- */}
        {single && single.kind.type === "connector" && (
          <>
            <div className="flex items-center gap-0.5">
              {(["curve", "orthogonal", "straight"] as ConnectorMode[]).map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() =>
                    onMutateElement(single.id, (el) =>
                      el.kind.type === "connector"
                        ? { ...el, kind: { ...el.kind, mode: m, waypoints: [] } }
                        : el,
                    )
                  }
                  className={cn(
                    "h-7 rounded px-2 font-hand text-xs capitalize",
                    single.kind.type === "connector" && single.kind.mode === m
                      ? "bg-marker font-bold text-primary-foreground"
                      : "text-ink hover:bg-paper-shade",
                  )}
                >
                  {m === "orthogonal" ? "Elbow" : m}
                </button>
              ))}
            </div>

            <select
              aria-label="Start arrowhead"
              value={single.kind.frontStyle}
              onChange={(e) => {
                const frontStyle = e.target.value as PointStyle
                onMutateElement(single.id, (el) =>
                  el.kind.type === "connector"
                    ? { ...el, kind: { ...el.kind, frontStyle } }
                    : el,
                )
              }}
              className="h-7 rounded border border-pencil-mark/50 bg-paper px-1 font-hand text-xs text-ink"
            >
              {POINT_STYLES.map((p) => (
                <option key={p} value={p}>
                  Start: {p}
                </option>
              ))}
            </select>

            <select
              aria-label="Target arrowhead"
              value={single.kind.rearStyle}
              onChange={(e) => {
                const rearStyle = e.target.value as PointStyle
                onMutateElement(single.id, (el) =>
                  el.kind.type === "connector"
                    ? { ...el, kind: { ...el.kind, rearStyle } }
                    : el,
                )
              }}
              className="h-7 rounded border border-pencil-mark/50 bg-paper px-1 font-hand text-xs text-ink"
            >
              {POINT_STYLES.map((p) => (
                <option key={p} value={p}>
                  End: {p}
                </option>
              ))}
            </select>

            <Popover>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  title="Connector Color"
                  className="flex size-7 items-center justify-center rounded hover:bg-paper-shade"
                >
                  <span
                    className="size-4 rounded-full border-2 border-paper"
                    style={{ backgroundColor: single.kind.stroke }}
                  />
                </button>
              </PopoverTrigger>
              <PopoverContent side="top" className="w-52 p-2">
                <div className="flex flex-wrap gap-1.5">
                  {INK_SWATCHES.map((sw) => (
                    <button
                      key={sw.id}
                      type="button"
                      title={sw.label}
                      onClick={() =>
                        onMutateElement(single.id, (el) =>
                          el.kind.type === "connector"
                            ? { ...el, kind: { ...el.kind, stroke: sw.hex } }
                            : el,
                        )
                      }
                      className="size-6 rounded-full border-2 border-paper"
                      style={{ backgroundColor: sw.hex }}
                    />
                  ))}
                </div>
              </PopoverContent>
            </Popover>

            <button
              type="button"
              onClick={() =>
                onMutateElement(single.id, (el) =>
                  el.kind.type === "connector"
                    ? { ...el, kind: { ...el.kind, dashed: !el.kind.dashed } }
                    : el,
                )
              }
              className="h-7 rounded px-2 font-hand text-xs text-ink hover:bg-paper-shade"
            >
              {single.kind.dashed ? "Dashed" : "Solid"}
            </button>

            <button
              type="button"
              onClick={() => onStartEditLabel(single.id)}
              className="h-7 rounded px-2 font-hand text-xs text-ink hover:bg-paper-shade"
            >
              Label
            </button>

            <button
              type="button"
              title="Re-route connector via Rust engine"
              onClick={() => onRouteConnector(single.id)}
              className="flex size-7 items-center justify-center rounded text-ink hover:bg-paper-shade"
            >
              <Icon name="rotate-cw" size={13} />
            </button>

            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- MINDMAP CONTROLS ---- */}
        {single && single.kind.type === "mindmap" && (
          <>
            {(["balanced", "right", "left"] as MindmapLayout[]).map((l) => (
              <button
                key={l}
                type="button"
                onClick={() =>
                  onMutateElement(single.id, (el) =>
                    el.kind.type === "mindmap" ? { ...el, kind: { ...el.kind, layout: l } } : el,
                  )
                }
                className={cn(
                  "h-7 rounded px-2 font-hand text-xs capitalize",
                  single.kind.type === "mindmap" && single.kind.layout === l
                    ? "bg-marker font-bold text-primary-foreground"
                    : "text-ink hover:bg-paper-shade",
                )}
              >
                {l}
              </button>
            ))}

            <select
              aria-label="Mindmap visual style"
              value={single.kind.style}
              onChange={(e) => {
                const style = e.target.value as MindmapStyle
                onMutateElement(single.id, (el) =>
                  el.kind.type === "mindmap" ? { ...el, kind: { ...el.kind, style } } : el,
                )
              }}
              className="h-7 rounded border border-pencil-mark/50 bg-paper px-1.5 font-hand text-xs text-ink"
            >
              <option value="one">Style 1</option>
              <option value="two">Style 2</option>
              <option value="three">Style 3</option>
              <option value="four">Style 4</option>
            </select>

            <button
              type="button"
              data-testid="mindmap-btn-add-child"
              onClick={() => onMindmapAddChild(single.id)}
              className="h-7 rounded bg-accent px-2 font-hand text-xs font-bold text-ink"
            >
              + Child (Tab)
            </button>

            <button
              type="button"
              data-testid="mindmap-btn-add-sibling"
              onClick={() => onMindmapAddSibling(single.id)}
              className="h-7 rounded px-2 font-hand text-xs text-ink hover:bg-paper-shade"
            >
              + Sibling
            </button>

            <button
              type="button"
              title="Auto-layout Mindmap"
              onClick={() => onMindmapAutoLayout(single.id)}
              className="flex size-7 items-center justify-center rounded text-ink hover:bg-paper-shade"
            >
              <Icon name="sparkles" size={13} />
            </button>

            <button
              type="button"
              title="Import Outline / XMind"
              onClick={onOpenMindmapImport}
              className="flex size-7 items-center justify-center rounded text-ink hover:bg-paper-shade"
            >
              <Icon name="upload" size={13} />
            </button>

            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- FRAME CONTROLS ---- */}
        {single && single.kind.type === "frame" && (
          <>
            <Popover>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  title="Frame Paper Fill"
                  className="flex h-7 items-center gap-1 rounded px-1.5 font-hand text-xs text-ink hover:bg-paper-shade"
                >
                  <span
                    className="size-4 rounded-xs border border-ink/40"
                    style={{ backgroundColor: single.kind.background ?? "var(--ll-paper)" }}
                  />
                  <span>Bg</span>
                </button>
              </PopoverTrigger>
              <PopoverContent side="top" className="w-52 p-2">
                <div className="flex flex-wrap gap-1.5">
                  {FILL_SWATCHES.map((sw) => (
                    <button
                      key={sw.id}
                      type="button"
                      title={sw.label}
                      onClick={() =>
                        onMutateElement(single.id, (el) =>
                          el.kind.type === "frame"
                            ? { ...el, kind: { ...el.kind, background: sw.value } }
                            : el,
                        )
                      }
                      className="size-6 rounded-xs border-2 border-pencil-mark/50"
                      style={{ backgroundColor: sw.value ?? "transparent" }}
                    />
                  ))}
                </div>
              </PopoverContent>
            </Popover>

            <div className="flex items-center gap-0.5 font-mono text-xs text-ink">
              <button
                type="button"
                title="Move slide earlier"
                onClick={() =>
                  onMutateElement(single.id, (el) =>
                    el.kind.type === "frame"
                      ? { ...el, kind: { ...el.kind, order: Math.max(0, el.kind.order - 1) } }
                      : el,
                  )
                }
                className="flex size-6 items-center justify-center rounded hover:bg-paper-shade"
              >
                <Icon name="minus" size={11} />
              </button>
              <span>#{single.kind.order + 1}</span>
              <button
                type="button"
                title="Move slide later"
                onClick={() =>
                  onMutateElement(single.id, (el) =>
                    el.kind.type === "frame"
                      ? { ...el, kind: { ...el.kind, order: el.kind.order + 1 } }
                      : el,
                  )
                }
                className="flex size-6 items-center justify-center rounded hover:bg-paper-shade"
              >
                <Icon name="plus" size={11} />
              </button>
            </div>

            <button
              type="button"
              onClick={() => onInsertFramePortal(single.id)}
              className="flex h-7 items-center gap-1 rounded bg-accent px-2 font-hand text-xs font-bold text-ink"
            >
              <Icon name="external-link" size={12} />
              <span>Insert Page Portal</span>
            </button>
            <button
              type="button"
              onClick={() => onExportFrameSvg(single.id)}
              className="flex h-7 items-center gap-1 rounded px-2 font-hand text-xs text-ink hover:bg-paper-shade"
            >
              <Icon name="download" size={12} />
              <span>Frame SVG</span>
            </button>
            <div className="mx-0.5 h-4 w-px bg-pencil-mark/40" />
          </>
        )}

        {/* ---- UNIVERSAL ACTIONS (Group, Align, Z-Order, Lock, Duplicate, Delete) ---- */}
        {selectedElements.length >= 2 && (
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="btn-group"
                aria-label="Group selection"
                onClick={onGroup}
                className="flex h-7 items-center gap-1 rounded px-2 font-hand text-xs font-bold text-ink hover:bg-paper-shade"
              >
                <Icon name="folder" size={13} />
                <span>Group</span>
              </button>
            </TooltipTrigger>
            <TooltipContent>Group (⌘G)</TooltipContent>
          </Tooltip>
        )}

        {canUngroup && single && (
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="btn-ungroup"
                aria-label="Ungroup"
                onClick={() => onUngroup(single.id)}
                className="flex h-7 items-center gap-1 rounded px-2 font-hand text-xs font-bold text-ink hover:bg-paper-shade"
              >
                <Icon name="folder-open" size={13} />
                <span>Ungroup</span>
              </button>
            </TooltipTrigger>
            <TooltipContent>Ungroup (⇧⌘G)</TooltipContent>
          </Tooltip>
        )}

        {selectedElements.length >= 2 && (
          <Popover>
            <Tooltip>
              <TooltipTrigger asChild>
                <PopoverTrigger asChild>
                  <button
                    type="button"
                    data-testid="btn-align-menu"
                    aria-label="Align and Distribute"
                    className="flex size-7 items-center justify-center rounded text-ink hover:bg-paper-shade"
                  >
                    <Icon name="sliders-horizontal" size={14} />
                  </button>
                </PopoverTrigger>
              </TooltipTrigger>
              <TooltipContent>Align &amp; Distribute</TooltipContent>
            </Tooltip>
            <PopoverContent side="top" className="w-48 p-1.5">
              <div className="grid gap-0.5">
                {ALIGN_ACTIONS.map((a) => (
                  <button
                    key={a.id}
                    type="button"
                    data-testid={`align-${a.id}`}
                    onClick={() => onAlign(a.id)}
                    className="rounded px-2 py-1 text-left font-hand text-xs text-ink hover:bg-paper-shade"
                  >
                    {a.label}
                  </button>
                ))}
              </div>
            </PopoverContent>
          </Popover>
        )}

        <Popover>
          <Tooltip>
            <TooltipTrigger asChild>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid="btn-zorder-menu"
                  aria-label="Layer Order"
                  className="flex size-7 items-center justify-center rounded text-ink hover:bg-paper-shade"
                >
                  <Icon name="chevrons-up-down" size={14} />
                </button>
              </PopoverTrigger>
            </TooltipTrigger>
            <TooltipContent>Layer Order</TooltipContent>
          </Tooltip>
          <PopoverContent side="top" className="w-40 p-1.5">
            <div className="grid gap-0.5">
              {Z_ACTIONS.map((z) => (
                <button
                  key={z.id}
                  type="button"
                  data-testid={`zorder-${z.id}`}
                  onClick={() => onReorder(z.id)}
                  className="rounded px-2 py-1 text-left font-hand text-xs text-ink hover:bg-paper-shade"
                >
                  {z.label}
                </button>
              ))}
            </div>
          </PopoverContent>
        </Popover>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-lock-toggle"
              aria-label={allLocked ? "Unlock selection" : "Lock selection"}
              onClick={onToggleLock}
              className={cn(
                "flex size-7 items-center justify-center rounded transition-colors",
                allLocked ? "bg-accent text-ink" : "text-ink hover:bg-paper-shade",
              )}
            >
              <Icon name={allLocked ? "lock" : "key-round"} size={14} />
            </button>
          </TooltipTrigger>
          <TooltipContent>{allLocked ? "Unlock" : "Lock"}</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-duplicate"
              aria-label="Duplicate selection"
              onClick={onDuplicate}
              className="flex size-7 items-center justify-center rounded text-ink hover:bg-paper-shade"
            >
              <Icon name="copy" size={14} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Duplicate (⌘D)</TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              data-testid="btn-delete"
              aria-label="Delete selection"
              onClick={onDelete}
              className="flex size-7 items-center justify-center rounded text-red hover:bg-red/12"
            >
              <Icon name="trash" size={14} />
            </button>
          </TooltipTrigger>
          <TooltipContent>Delete (⌫)</TooltipContent>
        </Tooltip>
      </Paper>
    </div>
  )
}
