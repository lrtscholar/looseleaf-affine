import * as React from "react"
import type { Viewport, XYWH } from "@/api/types"
import type {
  MarqueeRect,
  SmartGuide,
  TransformHandle,
} from "@/features/edgeless/types"
import { Icon } from "@/components/ui/icon"

interface SelectionOverlayProps {
  viewport: Viewport
  selectionBounds: XYWH | null
  singleRotation: number
  isLocked: boolean
  isMultiSelect: boolean
  marquee: MarqueeRect | null
  smartGuides: readonly SmartGuide[]
  eraserCursor: { sx: number; sy: number; radiusPx: number } | null
  onStartHandleDrag: (handle: TransformHandle, e: React.PointerEvent) => void
}

const HANDLES: readonly {
  id: Exclude<TransformHandle, "rotate">
  left: string
  top: string
  cursor: string
}[] = [
  { id: "nw", left: "0%", top: "0%", cursor: "nwse-resize" },
  { id: "n", left: "50%", top: "0%", cursor: "ns-resize" },
  { id: "ne", left: "100%", top: "0%", cursor: "nesw-resize" },
  { id: "e", left: "100%", top: "50%", cursor: "ew-resize" },
  { id: "se", left: "100%", top: "100%", cursor: "nwse-resize" },
  { id: "s", left: "50%", top: "100%", cursor: "ns-resize" },
  { id: "sw", left: "0%", top: "100%", cursor: "nesw-resize" },
  { id: "w", left: "0%", top: "50%", cursor: "ew-resize" },
]

export function SelectionOverlay({
  viewport,
  selectionBounds,
  singleRotation,
  isLocked,
  isMultiSelect,
  marquee,
  smartGuides,
  eraserCursor,
  onStartHandleDrag,
}: SelectionOverlayProps) {
  const toScreenX = (wx: number) => (wx - viewport.x) * viewport.zoom
  const toScreenY = (wy: number) => (wy - viewport.y) * viewport.zoom

  return (
    <div className="pointer-events-none absolute inset-0 z-20 overflow-hidden">
      {/* Smart Alignment Guides */}
      {smartGuides.length > 0 && (
        <svg className="pointer-events-none absolute inset-0 size-full overflow-visible">
          {smartGuides.map((g, idx) =>
            g.orientation === "v" ? (
              <line
                key={`vg-${idx}`}
                x1={toScreenX(g.pos)}
                y1={toScreenY(g.from)}
                x2={toScreenX(g.pos)}
                y2={toScreenY(g.to)}
                stroke="var(--ll-marker)"
                strokeWidth={1.5}
                strokeDasharray="5 4"
              />
            ) : (
              <line
                key={`hg-${idx}`}
                x1={toScreenX(g.from)}
                y1={toScreenY(g.pos)}
                x2={toScreenX(g.to)}
                y2={toScreenY(g.pos)}
                stroke="var(--ll-marker)"
                strokeWidth={1.5}
                strokeDasharray="5 4"
              />
            ),
          )}
        </svg>
      )}

      {/* Marquee Selection Box */}
      {marquee && (
        <div
          data-testid="edgeless-marquee"
          className="pointer-events-none absolute rounded-sm border-[1.5px] border-dashed"
          style={{
            left: toScreenX(marquee.x),
            top: toScreenY(marquee.y),
            width: Math.max(2, marquee.w * viewport.zoom),
            height: Math.max(2, marquee.h * viewport.zoom),
            borderColor: "var(--ll-ink-you)",
            backgroundColor: "color-mix(in srgb, var(--ll-ink-you) 12%, transparent)",
          }}
        />
      )}

      {/* Transform Bounding Box */}
      {selectionBounds && (
        <div
          data-testid="edgeless-selection-box"
          className="pointer-events-none absolute"
          style={{
            left: toScreenX(selectionBounds.x),
            top: toScreenY(selectionBounds.y),
            width: Math.max(12, selectionBounds.w * viewport.zoom),
            height: Math.max(12, selectionBounds.h * viewport.zoom),
            transform:
              !isMultiSelect && Math.abs(singleRotation) > 0.05
                ? `rotate(${singleRotation}deg)`
                : undefined,
            transformOrigin: "center center",
          }}
        >
          <div
            className="absolute inset-0 rounded-[3px] border-[1.5px]"
            style={{
              borderColor: isLocked ? "var(--ll-pencil-mark)" : "var(--ll-ink-you)",
              borderStyle: isLocked ? "dashed" : "solid",
              boxShadow: isLocked
                ? "none"
                : "0 0 0 1px color-mix(in srgb, var(--ll-paper) 75%, transparent)",
            }}
          />

          {/* Dimension Pill */}
          <div
            className="pointer-events-none absolute -bottom-6 left-1/2 -translate-x-1/2 rounded px-1.5 py-0.5 font-mono text-[10px] leading-none whitespace-nowrap"
            style={{
              backgroundColor: "var(--ll-ink-you)",
              color: "var(--ll-paper)",
            }}
          >
            {Math.round(selectionBounds.w)} × {Math.round(selectionBounds.h)}
            {!isMultiSelect && Math.abs(singleRotation) >= 0.5
              ? ` · ${Math.round(singleRotation)}°`
              : ""}
          </div>

          {isLocked ? (
            <div
              className="pointer-events-none absolute -top-7 left-1/2 flex -translate-x-1/2 items-center gap-1 rounded px-1.5 py-0.5 font-hand text-xs"
              style={{
                backgroundColor: "var(--ll-slip)",
                border: "1px solid var(--ll-pencil-mark)",
                color: "var(--ll-ink-soft)",
              }}
            >
              <Icon name="lock" size={11} />
              <span>Locked</span>
            </div>
          ) : (
            <>
              {/* Rotation Handle */}
              {!isMultiSelect && (
                <>
                  <div
                    className="pointer-events-none absolute -top-7 left-1/2 h-7 w-[1.5px] -translate-x-1/2"
                    style={{ backgroundColor: "var(--ll-ink-you)" }}
                  />
                  <button
                    type="button"
                    aria-label="Rotate element"
                    data-testid="transform-handle-rotate"
                    onPointerDown={(e) => {
                      e.stopPropagation()
                      onStartHandleDrag("rotate", e)
                    }}
                    className="pointer-events-auto absolute -top-10 left-1/2 flex size-6 -translate-x-1/2 cursor-grab items-center justify-center rounded-full border-[1.5px] shadow-xs transition-transform hover:scale-110 active:cursor-grabbing"
                    style={{
                      backgroundColor: "var(--ll-slip)",
                      borderColor: "var(--ll-ink-you)",
                      color: "var(--ll-ink-you)",
                    }}
                  >
                    <Icon name="rotate-cw" size={12} />
                  </button>
                </>
              )}

              {/* 8 Resize Handles */}
              {HANDLES.map((h) => (
                <div
                  key={h.id}
                  role="button"
                  aria-label={`Resize ${h.id}`}
                  data-testid={`transform-handle-${h.id}`}
                  onPointerDown={(e) => {
                    e.stopPropagation()
                    onStartHandleDrag(h.id, e)
                  }}
                  className="pointer-events-auto absolute size-3 -translate-x-1/2 -translate-y-1/2 rounded-[3px] border-[1.5px] shadow-xs transition-transform hover:scale-125"
                  style={{
                    left: h.left,
                    top: h.top,
                    cursor: h.cursor,
                    backgroundColor: "var(--ll-paper)",
                    borderColor: "var(--ll-ink-you)",
                  }}
                />
              ))}
            </>
          )}
        </div>
      )}

      {/* Vector Eraser Cursor Ring */}
      {eraserCursor && (
        <div
          aria-hidden="true"
          className="pointer-events-none fixed rounded-full border-2 border-dashed"
          style={{
            left: eraserCursor.sx - eraserCursor.radiusPx,
            top: eraserCursor.sy - eraserCursor.radiusPx,
            width: eraserCursor.radiusPx * 2,
            height: eraserCursor.radiusPx * 2,
            borderColor: "var(--ll-red)",
            backgroundColor: "color-mix(in srgb, var(--ll-red) 12%, transparent)",
          }}
        />
      )}
    </div>
  )
}
