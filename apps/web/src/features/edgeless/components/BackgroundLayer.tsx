import * as React from "react"
import type { EdgelessBackground, Viewport } from "@/api/types"

interface BackgroundLayerProps {
  background: EdgelessBackground
  viewport: Viewport
  darkMode: boolean
}

export const BackgroundLayer = React.memo(function BackgroundLayer({
  background,
  viewport,
  darkMode,
}: BackgroundLayerProps) {
  const step = Math.max(8, 24 * viewport.zoom)
  const majorStep = step * 4
  const ox = -viewport.x * viewport.zoom
  const oy = -viewport.y * viewport.zoom

  const modPos = (val: number, period: number): number => ((val % period) + period) % period

  if (background === "desk") {
    return (
      <div
        data-testid="edgeless-bg-desk"
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 overflow-hidden"
        style={{
          backgroundColor: "var(--ll-desk)",
          backgroundImage: "var(--ll-desk-vignette), var(--ll-tex-linen)",
          backgroundSize: "100% 100%, 160px 160px",
          backgroundPosition: `0 0, ${modPos(ox, 160)}px ${modPos(oy, 160)}px`,
        }}
      />
    )
  }

  if (background === "blank") {
    return (
      <div
        data-testid="edgeless-bg-blank"
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 overflow-hidden"
        style={{
          backgroundColor: "var(--ll-paper)",
          backgroundImage: "var(--ll-paper-light)",
        }}
      />
    )
  }

  if (background === "graph") {
    const fineOpacity = darkMode ? 0.16 : 0.24
    const majorOpacity = darkMode ? 0.3 : 0.42
    const fineColor = `color-mix(in srgb, var(--ll-check-rule) ${Math.round(fineOpacity * 100)}%, transparent)`
    const majorColor = `color-mix(in srgb, var(--ll-rule-blue) ${Math.round(majorOpacity * 100)}%, transparent)`

    return (
      <div
        data-testid="edgeless-bg-graph"
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 overflow-hidden"
        style={{
          backgroundColor: "var(--ll-graph)",
          backgroundImage: [
            `linear-gradient(to right, ${fineColor} 1px, transparent 1px)`,
            `linear-gradient(to bottom, ${fineColor} 1px, transparent 1px)`,
            `linear-gradient(to right, ${majorColor} 1.25px, transparent 1.25px)`,
            `linear-gradient(to bottom, ${majorColor} 1.25px, transparent 1.25px)`,
          ].join(", "),
          backgroundSize: `${step}px ${step}px, ${step}px ${step}px, ${majorStep}px ${majorStep}px, ${majorStep}px ${majorStep}px`,
          backgroundPosition: [
            `${modPos(ox, step)}px ${modPos(oy, step)}px`,
            `${modPos(ox, step)}px ${modPos(oy, step)}px`,
            `${modPos(ox, majorStep)}px ${modPos(oy, majorStep)}px`,
            `${modPos(ox, majorStep)}px ${modPos(oy, majorStep)}px`,
          ].join(", "),
        }}
      />
    )
  }

  // Default: DotGrid
  const dotRadius = Math.max(0.9, Math.min(2.2, 1.35 * Math.sqrt(viewport.zoom)))
  const dotColor = darkMode
    ? "color-mix(in srgb, var(--ll-pencil-mark) 45%, transparent)"
    : "color-mix(in srgb, var(--ll-pencil-mark) 55%, transparent)"

  return (
    <div
      data-testid="edgeless-bg-dotGrid"
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 overflow-hidden"
      style={{
        backgroundColor: "var(--ll-graph)",
        backgroundImage: `radial-gradient(circle, ${dotColor} ${dotRadius}px, transparent ${dotRadius + 0.35}px)`,
        backgroundSize: `${step}px ${step}px`,
        backgroundPosition: `${modPos(ox, step)}px ${modPos(oy, step)}px`,
      }}
    />
  )
})
