import * as React from "react"
import type { EdgelessBackground, EdgelessElement, Viewport } from "@/api/types"
import { Icon, type IconName } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { combinedBounds, elementBounds } from "@/features/edgeless/geometry"
import { cn } from "@/lib/utils"

interface ZoomMinimapControlsProps {
  viewport: Viewport
  stageSize: { w: number; h: number }
  elements: readonly EdgelessElement[]
  selectedIds: ReadonlySet<string>
  background: EdgelessBackground
  snapToGrid: boolean
  showMinimap: boolean
  onZoomIn: () => void
  onZoomOut: () => void
  onZoomReset: () => void
  onFitScreen: () => void
  onFitSelection: () => void
  onChangeBackground: (bg: EdgelessBackground) => void
  onToggleSnapToGrid: () => void
  onToggleMinimap: () => void
  onPanToWorldCenter: (wx: number, wy: number) => void
  onSwitchToPageMode?: () => void
}

const BG_OPTIONS: readonly { id: EdgelessBackground; label: string; icon: IconName }[] = [
  { id: "dotGrid", label: "Dot Grid", icon: "dot" },
  { id: "graph", label: "Graph Paper", icon: "layout-grid" },
  { id: "blank", label: "Blank Paper", icon: "file" },
  { id: "desk", label: "Desk Linen", icon: "layout-dashboard" },
]

export function ZoomMinimapControls({
  viewport,
  stageSize,
  elements,
  selectedIds,
  background,
  snapToGrid,
  showMinimap,
  onZoomIn,
  onZoomOut,
  onZoomReset,
  onFitScreen,
  onFitSelection,
  onChangeBackground,
  onToggleSnapToGrid,
  onToggleMinimap,
  onPanToWorldCenter,
  onSwitchToPageMode,
}: ZoomMinimapControlsProps) {
  const [bgOpen, setBgOpen] = React.useState(false)
  const minimapRef = React.useRef<HTMLDivElement>(null)
  const draggingMinimap = React.useRef(false)

  // Compute minimap world bounding box encompassing all elements + current viewport
  const mapMetrics = React.useMemo(() => {
    const viewW = stageSize.w / viewport.zoom
    const viewH = stageSize.h / viewport.zoom
    const viewRect = { x: viewport.x, y: viewport.y, w: viewW, h: viewH }
    const contentBounds = combinedBounds(elements)

    let minX = viewRect.x
    let minY = viewRect.y
    let maxX = viewRect.x + viewRect.w
    let maxY = viewRect.y + viewRect.h

    if (contentBounds) {
      minX = Math.min(minX, contentBounds.x)
      minY = Math.min(minY, contentBounds.y)
      maxX = Math.max(maxX, contentBounds.x + contentBounds.w)
      maxY = Math.max(maxY, contentBounds.y + contentBounds.h)
    }

    const pad = 160
    minX -= pad
    minY -= pad
    maxX += pad
    maxY += pad

    const worldW = Math.max(400, maxX - minX)
    const worldH = Math.max(300, maxY - minY)
    const mapW = 196
    const mapH = 128
    const scale = Math.min((mapW - 12) / worldW, (mapH - 12) / worldH)
    const offsetX = (mapW - worldW * scale) * 0.5
    const offsetY = (mapH - worldH * scale) * 0.5

    return { minX, minY, worldW, worldH, mapW, mapH, scale, offsetX, offsetY, viewRect }
  }, [elements, stageSize.w, stageSize.h, viewport])

  const handleMinimapPointer = (clientX: number, clientY: number) => {
    const el = minimapRef.current
    if (!el) return
    const rect = el.getBoundingClientRect()
    const mx = clientX - rect.left
    const my = clientY - rect.top
    const wx = mapMetrics.minX + (mx - mapMetrics.offsetX) / mapMetrics.scale
    const wy = mapMetrics.minY + (my - mapMetrics.offsetY) / mapMetrics.scale
    onPanToWorldCenter(wx, wy)
  }

  return (
    <>
      {/* Bottom-Left Zoom & View Controls */}
      <div
        className="pointer-events-auto absolute bottom-4 left-4 z-30 flex items-center gap-2"
        onPointerDown={(e) => e.stopPropagation()}
      >
        <Paper
          stock="slip"
          tilt={false}
          shadow="lift"
          className="flex items-center gap-0.5 rounded-md border border-pencil-mark/60 px-1.5 py-1"
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                aria-label="Zoom out"
                onClick={onZoomOut}
                className="flex size-7 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade"
              >
                <Icon name="minus" size={14} />
              </button>
            </TooltipTrigger>
            <TooltipContent>Zoom Out (-)</TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="zoom-display"
                aria-label="Reset zoom to 100%"
                onClick={onZoomReset}
                className="min-w-12 rounded px-1.5 py-1 text-center font-mono text-xs font-semibold text-ink transition-colors hover:bg-paper-shade"
              >
                {Math.round(viewport.zoom * 100)}%
              </button>
            </TooltipTrigger>
            <TooltipContent>Reset to 100% (0)</TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                aria-label="Zoom in"
                onClick={onZoomIn}
                className="flex size-7 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade"
              >
                <Icon name="plus" size={14} />
              </button>
            </TooltipTrigger>
            <TooltipContent>Zoom In (+)</TooltipContent>
          </Tooltip>

          <div className="mx-1 h-4 w-px bg-pencil-mark/40" />

          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="btn-fit-screen"
                aria-label="Fit to screen"
                onClick={onFitScreen}
                className="flex size-7 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade"
              >
                <Icon name="frame" size={14} />
              </button>
            </TooltipTrigger>
            <TooltipContent>Fit to Screen (Shift+1)</TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="btn-fit-selection"
                aria-label="Fit selection"
                disabled={selectedIds.size === 0}
                onClick={onFitSelection}
                className="flex size-7 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade disabled:opacity-40"
              >
                <Icon name="search" size={14} />
              </button>
            </TooltipTrigger>
            <TooltipContent>Fit Selection (Shift+2)</TooltipContent>
          </Tooltip>

          <div className="mx-1 h-4 w-px bg-pencil-mark/40" />

          {/* Background Switcher */}
          <Popover open={bgOpen} onOpenChange={setBgOpen}>
            <Tooltip>
              <TooltipTrigger asChild>
                <PopoverTrigger asChild>
                  <button
                    type="button"
                    data-testid="btn-background-switcher"
                    aria-label="Switch canvas surface background"
                    className="flex size-7 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade"
                  >
                    <Icon name="layout-dashboard" size={14} />
                  </button>
                </PopoverTrigger>
              </TooltipTrigger>
              <TooltipContent>Surface Background</TooltipContent>
            </Tooltip>
            <PopoverContent side="top" align="start" className="w-44 p-2">
              <div className="mb-1 px-1.5 font-hand text-xs font-bold text-ink-muted">
                Desk Surface
              </div>
              <div className="grid gap-1">
                {BG_OPTIONS.map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    data-testid={`bg-option-${opt.id}`}
                    onClick={() => {
                      onChangeBackground(opt.id)
                      setBgOpen(false)
                    }}
                    className={cn(
                      "flex items-center gap-2 rounded px-2 py-1.5 text-left font-hand text-sm transition-colors",
                      background === opt.id
                        ? "bg-accent font-bold text-ink"
                        : "text-ink-soft hover:bg-paper-shade",
                    )}
                  >
                    <Icon name={opt.icon} size={14} />
                    <span>{opt.label}</span>
                  </button>
                ))}
              </div>
            </PopoverContent>
          </Popover>

          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="btn-grid-snap"
                aria-label="Toggle grid snap"
                aria-pressed={snapToGrid}
                onClick={onToggleSnapToGrid}
                className={cn(
                  "flex size-7 items-center justify-center rounded transition-colors",
                  snapToGrid
                    ? "bg-accent text-ink-you"
                    : "text-ink hover:bg-paper-shade",
                )}
              >
                <Icon name="layout-grid" size={14} />
              </button>
            </TooltipTrigger>
            <TooltipContent>Grid Snap ({snapToGrid ? "On" : "Off"})</TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                data-testid="btn-minimap-toggle"
                aria-label="Toggle minimap"
                aria-pressed={showMinimap}
                onClick={onToggleMinimap}
                className={cn(
                  "flex size-7 items-center justify-center rounded transition-colors",
                  showMinimap
                    ? "bg-accent text-ink-you"
                    : "text-ink hover:bg-paper-shade",
                )}
              >
                <Icon name="map" size={14} />
              </button>
            </TooltipTrigger>
            <TooltipContent>Minimap ({showMinimap ? "Visible" : "Hidden"})</TooltipContent>
          </Tooltip>

          {onSwitchToPageMode && (
            <>
              <div className="mx-1 h-4 w-px bg-pencil-mark/40" />
              <Tooltip>
                <TooltipTrigger asChild>
                  <button
                    type="button"
                    aria-label="Switch to Page Mode"
                    onClick={onSwitchToPageMode}
                    className="flex h-7 items-center gap-1 rounded px-2 font-hand text-xs font-bold text-ink transition-colors hover:bg-paper-shade"
                  >
                    <Icon name="book-open" size={13} />
                    <span className="hidden sm:inline">Page</span>
                  </button>
                </TooltipTrigger>
                <TooltipContent>Switch to Page Mode</TooltipContent>
              </Tooltip>
            </>
          )}
        </Paper>
      </div>

      {/* Bottom-Right Interactive Minimap */}
      {showMinimap && (
        <div
          className="pointer-events-auto absolute right-4 bottom-4 z-30"
          onPointerDown={(e) => e.stopPropagation()}
        >
          <Paper
            stock="slip"
            tilt={false}
            shadow="lift"
            className="overflow-hidden rounded-md border border-pencil-mark/60 p-1"
          >
            <div
              ref={minimapRef}
              data-testid="edgeless-minimap"
              role="region"
              aria-label="Canvas minimap"
              onPointerDown={(e) => {
                e.preventDefault()
                draggingMinimap.current = true
                e.currentTarget.setPointerCapture(e.pointerId)
                handleMinimapPointer(e.clientX, e.clientY)
              }}
              onPointerMove={(e) => {
                if (!draggingMinimap.current) return
                handleMinimapPointer(e.clientX, e.clientY)
              }}
              onPointerUp={() => {
                draggingMinimap.current = false
              }}
              className="relative cursor-crosshair overflow-hidden rounded-xs bg-graph"
              style={{ width: mapMetrics.mapW, height: mapMetrics.mapH }}
            >
              <svg
                width={mapMetrics.mapW}
                height={mapMetrics.mapH}
                className="pointer-events-none block"
              >
                {elements.map((el) => {
                  const b = elementBounds(el)
                  const x = mapMetrics.offsetX + (b.x - mapMetrics.minX) * mapMetrics.scale
                  const y = mapMetrics.offsetY + (b.y - mapMetrics.minY) * mapMetrics.scale
                  const w = Math.max(2, b.w * mapMetrics.scale)
                  const h = Math.max(2, b.h * mapMetrics.scale)
                  const isSel = selectedIds.has(el.id)

                  if (el.kind.type === "frame") {
                    return (
                      <rect
                        key={el.id}
                        x={x}
                        y={y}
                        width={w}
                        height={h}
                        rx={1.5}
                        fill="var(--ll-paper)"
                        fillOpacity={0.7}
                        stroke={isSel ? "var(--ll-ink-you)" : "var(--ll-pencil-mark)"}
                        strokeWidth={1}
                        strokeDasharray="2 2"
                      />
                    )
                  }
                  if (el.kind.type === "stickyNote") {
                    return (
                      <rect
                        key={el.id}
                        x={x}
                        y={y}
                        width={w}
                        height={h}
                        rx={1}
                        fill={`var(--ll-sticky-${el.kind.color})`}
                        stroke={isSel ? "var(--ll-ink-you)" : "var(--ll-pencil-mark)"}
                        strokeWidth={isSel ? 1.2 : 0.6}
                      />
                    )
                  }
                  if (el.kind.type === "mindmap") {
                    return (
                      <rect
                        key={el.id}
                        x={x}
                        y={y}
                        width={w}
                        height={h}
                        rx={2}
                        fill="var(--ll-marker)"
                        fillOpacity={0.28}
                        stroke="var(--ll-marker)"
                        strokeWidth={0.9}
                      />
                    )
                  }
                  if (el.kind.type === "noteCard") {
                    return (
                      <rect
                        key={el.id}
                        x={x}
                        y={y}
                        width={w}
                        height={h}
                        rx={1.5}
                        fill="var(--ll-card)"
                        stroke="var(--ll-ink)"
                        strokeWidth={0.8}
                      />
                    )
                  }
                  if (el.kind.type === "connector") {
                    return (
                      <rect
                        key={el.id}
                        x={x}
                        y={y}
                        width={w}
                        height={h}
                        fill="none"
                        stroke="var(--ll-ink-you)"
                        strokeOpacity={0.5}
                        strokeWidth={0.7}
                      />
                    )
                  }
                  return (
                    <rect
                      key={el.id}
                      x={x}
                      y={y}
                      width={w}
                      height={h}
                      rx={1}
                      fill={isSel ? "var(--ll-ink-you)" : "var(--ll-pencil)"}
                      fillOpacity={isSel ? 0.55 : 0.35}
                    />
                  )
                })}

                {/* Active Viewport Rectangle */}
                <rect
                  x={mapMetrics.offsetX + (mapMetrics.viewRect.x - mapMetrics.minX) * mapMetrics.scale}
                  y={mapMetrics.offsetY + (mapMetrics.viewRect.y - mapMetrics.minY) * mapMetrics.scale}
                  width={Math.max(8, mapMetrics.viewRect.w * mapMetrics.scale)}
                  height={Math.max(6, mapMetrics.viewRect.h * mapMetrics.scale)}
                  rx={2}
                  fill="var(--ll-ink-you)"
                  fillOpacity={0.14}
                  stroke="var(--ll-ink-you)"
                  strokeWidth={1.5}
                />
              </svg>
            </div>
          </Paper>
        </div>
      )}
    </>
  )
}
