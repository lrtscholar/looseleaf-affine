import * as React from "react"
import type { EdgelessBackground, EdgelessElement, Viewport } from "@/api/types"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { BackgroundLayer } from "@/features/edgeless/components/BackgroundLayer"
import { fitBoundsInViewport } from "@/features/edgeless/geometry"
import { cn } from "@/lib/utils"

interface LaserPoint {
  x: number
  y: number
  t: number
}

interface PresentationOverlayProps {
  frames: readonly EdgelessElement[]
  background: EdgelessBackground
  darkMode: boolean
  renderWorldContent: (viewport: Viewport) => React.ReactNode
  onExit: () => void
  onCreateFirstFrame?: () => void
}

export function PresentationOverlay({
  frames,
  background,
  darkMode,
  renderWorldContent,
  onExit,
  onCreateFirstFrame,
}: PresentationOverlayProps) {
  const [slideIdx, setSlideIdx] = React.useState(0)
  const [laserEnabled, setLaserEnabled] = React.useState(true)
  const [stageSize, setStageSize] = React.useState(() => ({
    w: typeof window !== "undefined" ? window.innerWidth : 1280,
    h: typeof window !== "undefined" ? window.innerHeight : 720,
  }))
  const laserCanvasRef = React.useRef<HTMLCanvasElement>(null)
  const trailRef = React.useRef<LaserPoint[]>([])
  const pointerDownRef = React.useRef(false)
  const cursorPosRef = React.useRef<{ x: number; y: number } | null>(null)

  React.useEffect(() => {
    const onResize = () => {
      setStageSize({ w: window.innerWidth, h: window.innerHeight })
    }
    window.addEventListener("resize", onResize)
    return () => window.removeEventListener("resize", onResize)
  }, [])

  React.useEffect(() => {
    if (slideIdx >= frames.length && frames.length > 0) {
      setSlideIdx(frames.length - 1)
    }
  }, [frames.length, slideIdx])

  const goPrev = React.useCallback(() => {
    setSlideIdx((i) => Math.max(0, i - 1))
  }, [])

  const goNext = React.useCallback(() => {
    setSlideIdx((i) => Math.min(Math.max(0, frames.length - 1), i + 1))
  }, [frames.length])

  React.useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault()
        onExit()
      } else if (e.key === "ArrowRight" || e.key === " " || e.key === "PageDown") {
        e.preventDefault()
        goNext()
      } else if (e.key === "ArrowLeft" || e.key === "PageUp") {
        e.preventDefault()
        goPrev()
      } else if (e.key.toLowerCase() === "l") {
        setLaserEnabled((v) => !v)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [goNext, goPrev, onExit])

  // Smooth fading crimson ink laser trail loop
  React.useEffect(() => {
    let rafId = 0
    const TRAIL_MS = 520

    const draw = () => {
      const canvas = laserCanvasRef.current
      if (canvas) {
        const dpr = Math.min(2, window.devicePixelRatio || 1)
        const targetW = Math.round(stageSize.w * dpr)
        const targetH = Math.round(stageSize.h * dpr)
        if (canvas.width !== targetW || canvas.height !== targetH) {
          canvas.width = targetW
          canvas.height = targetH
        }
        const ctx = canvas.getContext("2d")
        if (ctx) {
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
          ctx.clearRect(0, 0, stageSize.w, stageSize.h)
          const now = performance.now()
          trailRef.current = trailRef.current.filter((pt) => now - pt.t < TRAIL_MS)
          const pts = trailRef.current

          if (laserEnabled && pts.length > 1) {
            ctx.lineCap = "round"
            ctx.lineJoin = "round"
            for (let i = 1; i < pts.length; i++) {
              const a = pts[i - 1]
              const b = pts[i]
              const age = (now - b.t) / TRAIL_MS
              const alpha = Math.max(0, 1 - age)
              ctx.beginPath()
              ctx.moveTo(a.x, a.y)
              ctx.lineTo(b.x, b.y)
              ctx.strokeStyle = `rgba(218, 46, 36, ${(alpha * 0.45).toFixed(3)})`
              ctx.lineWidth = 10 * alpha + 2
              ctx.stroke()

              ctx.beginPath()
              ctx.moveTo(a.x, a.y)
              ctx.lineTo(b.x, b.y)
              ctx.strokeStyle = `rgba(255, 88, 66, ${(alpha * 0.92).toFixed(3)})`
              ctx.lineWidth = 3.5 * alpha + 1
              ctx.stroke()
            }
          }

          if (laserEnabled && cursorPosRef.current) {
            const { x, y } = cursorPosRef.current
            ctx.beginPath()
            ctx.arc(x, y, 10, 0, Math.PI * 2)
            ctx.fillStyle = "rgba(220, 48, 36, 0.25)"
            ctx.fill()
            ctx.beginPath()
            ctx.arc(x, y, 4.5, 0, Math.PI * 2)
            ctx.fillStyle = "#e53935"
            ctx.fill()
            ctx.beginPath()
            ctx.arc(x, y, 1.8, 0, Math.PI * 2)
            ctx.fillStyle = "#fff5f2"
            ctx.fill()
          }
        }
      }
      rafId = requestAnimationFrame(draw)
    }

    rafId = requestAnimationFrame(draw)
    return () => cancelAnimationFrame(rafId)
  }, [laserEnabled, stageSize.h, stageSize.w])

  const activeFrame = frames[slideIdx] ?? null
  const activeViewport = React.useMemo<Viewport>(() => {
    if (!activeFrame) return { x: 0, y: 0, zoom: 1 }
    return fitBoundsInViewport(activeFrame.xywh, stageSize.w, stageSize.h, 64)
  }, [activeFrame, stageSize.w, stageSize.h])

  const activeTitle =
    activeFrame && activeFrame.kind.type === "frame" ? activeFrame.kind.title : "Presentation"

  return (
    <div
      data-testid="presentation-overlay"
      className="fixed inset-0 z-(--ll-z-splash) select-none overflow-hidden"
      style={{
        cursor: laserEnabled ? "none" : "default",
      }}
      onPointerDown={(e) => {
        pointerDownRef.current = true
        if (laserEnabled) {
          cursorPosRef.current = { x: e.clientX, y: e.clientY }
          trailRef.current.push({ x: e.clientX, y: e.clientY, t: performance.now() })
        }
      }}
      onPointerMove={(e) => {
        if (!laserEnabled) return
        cursorPosRef.current = { x: e.clientX, y: e.clientY }
        trailRef.current.push({ x: e.clientX, y: e.clientY, t: performance.now() })
      }}
      onPointerUp={() => {
        pointerDownRef.current = false
      }}
      onPointerLeave={() => {
        cursorPosRef.current = null
      }}
    >
      <BackgroundLayer background={background} viewport={activeViewport} darkMode={darkMode} />

      {/* Smoothly Animated Camera Layer */}
      {activeFrame ? (
        <div className="pointer-events-none absolute inset-0 overflow-hidden">
          <div
            className="absolute top-0 left-0 origin-top-left transition-transform duration-500 ease-out"
            style={{
              transform: `scale(${activeViewport.zoom}) translate3d(${-activeViewport.x}px, ${-activeViewport.y}px, 0)`,
            }}
          >
            {renderWorldContent(activeViewport)}
          </div>
        </div>
      ) : (
        <div className="relative z-10 flex h-full items-center justify-center p-6">
          <Paper stock="paper" tape="top" className="grid max-w-md gap-4 p-8 text-center">
            <h2 className="font-script text-3xl font-bold text-ink">No Slide Frames Yet</h2>
            <p className="font-hand text-base text-ink-muted">
              Add a 16:9 Frame artboard onto the canvas to present slides with smooth camera glides
              and the laser ink pointer.
            </p>
            <div className="flex items-center justify-center gap-2">
              {onCreateFirstFrame && (
                <Button
                  type="button"
                  size="sm"
                  onClick={() => {
                    onCreateFirstFrame()
                    onExit()
                  }}
                >
                  <Icon name="frame" size={14} />
                  <span>Create 16:9 Slide Frame</span>
                </Button>
              )}
              <Button type="button" variant="outline" size="sm" onClick={onExit}>
                <Icon name="x" size={14} />
                <span>Exit</span>
              </Button>
            </div>
          </Paper>
        </div>
      )}

      {/* Interactive Laser Pointer Ink Trail Canvas */}
      <canvas
        ref={laserCanvasRef}
        data-testid="presentation-laser-canvas"
        className="pointer-events-none fixed inset-0 z-20 size-full"
      />

      {/* Top Slide Title Pill */}
      {activeFrame && (
        <div
          className="pointer-events-auto fixed top-4 left-4 z-30"
          style={{ cursor: "default" }}
          onPointerDown={(e) => e.stopPropagation()}
        >
          <Paper
            stock="slip"
            tilt={false}
            shadow="lift"
            className="flex items-center gap-2 rounded-md border border-pencil-mark/60 px-3 py-1.5"
          >
            <span className="rounded bg-marker px-1.5 py-0.5 font-mono text-xs font-bold text-primary-foreground">
              {slideIdx + 1} / {frames.length}
            </span>
            <span className="font-hand text-sm font-bold text-ink">{activeTitle}</span>
          </Paper>
        </div>
      )}

      {/* Bottom Floating Presentation Controls */}
      <div
        className="pointer-events-auto fixed bottom-6 left-1/2 z-30 -translate-x-1/2"
        style={{ cursor: "default" }}
        onPointerDown={(e) => e.stopPropagation()}
      >
        <Paper
          stock="slip"
          tilt={false}
          shadow="paper"
          className="flex items-center gap-2 rounded-lg border border-pencil-mark/70 px-3 py-2"
        >
          <button
            type="button"
            data-testid="presentation-prev"
            aria-label="Previous slide"
            disabled={slideIdx <= 0}
            onClick={goPrev}
            className="flex size-8 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade disabled:opacity-40"
          >
            <Icon name="skip-back" size={16} />
          </button>

          {/* Scrubber Dots */}
          <div className="flex items-center gap-1.5 px-1">
            {frames.map((frame, i) => (
              <button
                key={frame.id}
                type="button"
                aria-label={`Go to slide ${i + 1}`}
                onClick={() => setSlideIdx(i)}
                className={cn(
                  "h-2.5 rounded-full transition-all",
                  i === slideIdx
                    ? "w-7 bg-marker"
                    : "w-2.5 bg-pencil-mark/60 hover:bg-ink-soft",
                )}
              />
            ))}
          </div>

          <button
            type="button"
            data-testid="presentation-next"
            aria-label="Next slide"
            disabled={slideIdx >= frames.length - 1}
            onClick={goNext}
            className="flex size-8 items-center justify-center rounded text-ink transition-colors hover:bg-paper-shade disabled:opacity-40"
          >
            <Icon name="skip-forward" size={16} />
          </button>

          <div className="mx-1 h-5 w-px bg-pencil-mark/40" />

          <button
            type="button"
            data-testid="presentation-laser-toggle"
            aria-pressed={laserEnabled}
            onClick={() => setLaserEnabled((v) => !v)}
            className={cn(
              "flex h-8 items-center gap-1.5 rounded px-2.5 font-hand text-xs font-bold transition-colors",
              laserEnabled
                ? "bg-red/15 text-red"
                : "text-ink-soft hover:bg-paper-shade",
            )}
          >
            <Icon name="circle-dot" size={14} />
            <span>Laser (L)</span>
          </button>

          <button
            type="button"
            data-testid="presentation-exit"
            onClick={onExit}
            className="flex h-8 items-center gap-1 rounded px-2.5 font-hand text-xs font-bold text-ink transition-colors hover:bg-paper-shade"
          >
            <Icon name="x" size={14} />
            <span>Exit (Esc)</span>
          </button>
        </Paper>
      </div>
    </div>
  )
}
