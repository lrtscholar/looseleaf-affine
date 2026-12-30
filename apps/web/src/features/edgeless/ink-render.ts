import type { PenKind, ShapeType } from "@/api/types"
import { stroke as penStroke } from "@/lib/ink/pen"
import { boxLines, chain, loopLines } from "@/lib/ink/shapes"
import { makeRng } from "@/lib/ink/rng"
import type { PenName, Pt, RibbonLayer } from "@/lib/ink/types"

export interface InkRibbonRender {
  layers: { d: string; opacity: number; rule?: "evenodd" }[]
}

const SHAPE_CACHE = new Map<string, InkRibbonRender>()
const STROKE_CACHE = new Map<string, InkRibbonRender>()
const CACHE_LIMIT = 800

function putCache<T>(map: Map<string, T>, key: string, value: T): T {
  if (map.size >= CACHE_LIMIT) {
    const oldest = map.keys().next().value
    if (oldest !== undefined) map.delete(oldest)
  }
  map.set(key, value)
  return value
}

/**
 * Clean geometric SVG path in local `[0..w, 0..h]` coordinates for shape fill
 * and `general` shape outline mode.
 */
export function buildCleanShapePath(
  shapeType: ShapeType,
  w: number,
  h: number,
  radius: number,
): string {
  const sw = Math.max(4, w)
  const sh = Math.max(4, h)
  switch (shapeType) {
    case "rect":
      return `M 0 0 H ${sw.toFixed(1)} V ${sh.toFixed(1)} H 0 Z`
    case "roundedRect": {
      const r = Math.min(Math.max(0, radius || 12), sw * 0.45, sh * 0.45)
      if (r < 0.5) return `M 0 0 H ${sw.toFixed(1)} V ${sh.toFixed(1)} H 0 Z`
      return [
        `M ${r.toFixed(1)} 0`,
        `H ${(sw - r).toFixed(1)}`,
        `A ${r.toFixed(1)} ${r.toFixed(1)} 0 0 1 ${sw.toFixed(1)} ${r.toFixed(1)}`,
        `V ${(sh - r).toFixed(1)}`,
        `A ${r.toFixed(1)} ${r.toFixed(1)} 0 0 1 ${(sw - r).toFixed(1)} ${sh.toFixed(1)}`,
        `H ${r.toFixed(1)}`,
        `A ${r.toFixed(1)} ${r.toFixed(1)} 0 0 1 0 ${(sh - r).toFixed(1)}`,
        `V ${r.toFixed(1)}`,
        `A ${r.toFixed(1)} ${r.toFixed(1)} 0 0 1 ${r.toFixed(1)} 0`,
        "Z",
      ].join(" ")
    }
    case "ellipse": {
      const rx = sw * 0.5
      const ry = sh * 0.5
      return `M ${rx.toFixed(1)} 0 A ${rx.toFixed(1)} ${ry.toFixed(1)} 0 1 0 ${rx.toFixed(1)} ${sh.toFixed(1)} A ${rx.toFixed(1)} ${ry.toFixed(1)} 0 1 0 ${rx.toFixed(1)} 0 Z`
    }
    case "diamond": {
      const cx = sw * 0.5
      const cy = sh * 0.5
      return `M ${cx.toFixed(1)} 0 L ${sw.toFixed(1)} ${cy.toFixed(1)} L ${cx.toFixed(1)} ${sh.toFixed(1)} L 0 ${cy.toFixed(1)} Z`
    }
    case "triangle": {
      const cx = sw * 0.5
      return `M ${cx.toFixed(1)} 0 L ${sw.toFixed(1)} ${sh.toFixed(1)} L 0 ${sh.toFixed(1)} Z`
    }
  }
}

function collectRibbonLayers(rawLayers: readonly RibbonLayer[]): InkRibbonRender {
  return {
    layers: rawLayers
      .filter((l) => l.d.length > 0)
      .map((l) => ({ d: l.d, opacity: l.op, rule: l.rule })),
  }
}

/**
 * Generate authentic Looseleaf hand-drawn felt-tip outline ribbons in local `[0..w, 0..h]`
 * using `lib/ink/shapes` + `lib/ink/pen`.
 */
export function buildScribbledShapeRibbons(
  seed: string,
  shapeType: ShapeType,
  w: number,
  h: number,
  radius: number,
  strokeWidth: number,
): InkRibbonRender {
  const qW = Math.round(w)
  const qH = Math.round(h)
  const qSw = Math.round(strokeWidth * 10)
  const key = `${seed}|${shapeType}|${qW}x${qH}|${Math.round(radius)}|${qSw}`
  const hit = SHAPE_CACHE.get(key)
  if (hit) return hit

  const rng = makeRng(`shape:${seed}`)
  const sw = Math.max(8, w)
  const sh = Math.max(8, h)
  const widthScale = Math.max(0.65, strokeWidth / 1.7)
  const layers: RibbonLayer[] = []

  if (shapeType === "rect" || shapeType === "roundedRect") {
    const corner = shapeType === "roundedRect" ? Math.min(Math.max(6, radius || 12), sw * 0.35, sh * 0.35) : 2.2
    const lines = boxLines(rng.fork("box"), 0, 0, sw, sh, { corner, loose: 1.05, wobble: 1 })
    for (const l of lines) {
      const res = penStroke(l.pts, "ink", rng.fork("s"), {
        ...l.o,
        width: widthScale,
        tier: "lo",
      })
      layers.push(...res.layers)
    }
  } else if (shapeType === "ellipse") {
    const lines = loopLines(rng.fork("loop"), sw * 0.5, sh * 0.5, sw * 0.5, sh * 0.5, {
      turns: 1.07,
      breathe: 0.025,
      loose: 0.8,
    })
    for (const l of lines) {
      const res = penStroke(l.pts, "ink", rng.fork("s"), {
        ...l.o,
        width: widthScale,
        tier: "lo",
      })
      layers.push(...res.layers)
    }
  } else if (shapeType === "diamond") {
    const cx = sw * 0.5
    const cy = sh * 0.5
    const vs: Pt[] = [
      [cx, 0],
      [sw, cy],
      [cx, sh],
      [0, cy],
      [cx + rng.range(1.5, 3), rng.range(0.5, 2)],
    ]
    const bows = [rng.gauss(0, 1.2), rng.gauss(0, 1.2), rng.gauss(0, 1.2), rng.gauss(0, 1.2)]
    const pts = chain(vs, bows, 4, rng.fork("chain"))
    const res = penStroke(pts, "ink", rng.fork("s"), {
      width: widthScale,
      wobble: 0.38,
      start: "soft",
      end: "flick",
      tier: "lo",
    })
    layers.push(...res.layers)
  } else {
    // triangle
    const cx = sw * 0.5
    const vs: Pt[] = [
      [cx, 0],
      [sw, sh],
      [0, sh],
      [cx + rng.range(1, 2.5), rng.range(1, 3)],
    ]
    const bows = [rng.gauss(0, 1.2), rng.gauss(0, 1.2), rng.gauss(0, 1.2)]
    const pts = chain(vs, bows, 4, rng.fork("chain"))
    const res = penStroke(pts, "ink", rng.fork("s"), {
      width: widthScale,
      wobble: 0.38,
      start: "soft",
      end: "flick",
      tier: "lo",
    })
    layers.push(...res.layers)
  }

  return putCache(SHAPE_CACHE, key, collectRibbonLayers(layers))
}

/**
 * Render freehand brush or highlighter strokes using Looseleaf's `pen.stroke()`
 * for organic felt-tip pooling, graphite tooth, chisel marker, and translucent highlighter.
 */
export function buildFreehandRibbons(
  seed: string,
  rawPoints: readonly [number, number, number][],
  penKind: PenKind | "highlighter",
  strokeWidth: number,
  isLive = false,
): InkRibbonRender {
  if (rawPoints.length === 0) return { layers: [] }

  // Fast live smooth path for active drawing (commits to full Looseleaf ribbon on pointer up!)
  if (isLive && rawPoints.length > 80) {
    return buildFastSmoothStroke(rawPoints, penKind === "highlighter" ? 0.42 : 0.92)
  }

  const last = rawPoints[rawPoints.length - 1]
  const key = `${seed}|${penKind}|${Math.round(strokeWidth * 10)}|${rawPoints.length}|${Math.round(last[0])},${Math.round(last[1])}`
  if (!isLive) {
    const hit = STROKE_CACHE.get(key)
    if (hit) return hit
  }

  // Decimate closely packed points while preserving pressure
  const pts: Pt[] = []
  const pressures: number[] = []
  for (let i = 0; i < rawPoints.length; i++) {
    const p = rawPoints[i]
    if (!Number.isFinite(p[0]) || !Number.isFinite(p[1])) continue
    const prev = pts[pts.length - 1]
    if (prev && i < rawPoints.length - 1 && Math.hypot(p[0] - prev[0], p[1] - prev[1]) < 2.2) {
      continue
    }
    pts.push([p[0], p[1]])
    pressures.push(Number.isFinite(p[2]) ? p[2] : 0.5)
  }
  if (pts.length === 0) return { layers: [] }

  const penName: PenName =
    penKind === "highlighter"
      ? "hi"
      : penKind === "graphite"
        ? "pencil"
        : penKind === "marker"
          ? "terracotta"
          : "ink"
  const baseWidth =
    penKind === "highlighter" ? 14 : penKind === "marker" ? 9 : penKind === "graphite" ? 1.5 : 1.7
  const widthScale = Math.max(0.35, strokeWidth / baseWidth)

  const cum: number[] = [0]
  for (let i = 1; i < pts.length; i++) {
    cum.push(cum[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]))
  }
  const totalL = cum[cum.length - 1] || 1
  const pressFn = (t: number): number => {
    const s = Math.max(0, Math.min(1, t)) * totalL
    let i = 1
    while (i < cum.length - 1 && cum[i] < s) i++
    const span = cum[i] - cum[i - 1] || 1
    const u = Math.max(0, Math.min(1, (s - cum[i - 1]) / span))
    const p = pressures[i - 1] + (pressures[i] - pressures[i - 1]) * u
    return 0.65 + Math.max(0.1, Math.min(1, p)) * 0.7
  }

  const rng = makeRng(`stroke:${seed}`)
  const res = penStroke(pts, penName, rng, {
    width: widthScale,
    press: pressFn,
    wobble: penKind === "highlighter" ? 0.25 : 0.45,
    simple: isLive || pts.length > 160,
    tier: "lo",
  })

  const rendered = collectRibbonLayers(res.layers)
  return isLive ? rendered : putCache(STROKE_CACHE, key, rendered)
}

function buildFastSmoothStroke(
  points: readonly [number, number, number][],
  opacity: number,
): InkRibbonRender {
  if (points.length === 0) return { layers: [] }
  let d = `M ${points[0][0].toFixed(1)} ${points[0][1].toFixed(1)}`
  for (let i = 1; i < points.length - 1; i++) {
    const mx = (points[i][0] + points[i + 1][0]) * 0.5
    const my = (points[i][1] + points[i + 1][1]) * 0.5
    d += ` Q ${points[i][0].toFixed(1)} ${points[i][1].toFixed(1)} ${mx.toFixed(1)} ${my.toFixed(1)}`
  }
  const end = points[points.length - 1]
  d += ` L ${end[0].toFixed(1)} ${end[1].toFixed(1)}`
  return { layers: [{ d, opacity }] }
}

/**
 * Resolve stored ink/stroke colors so default dark charcoal ink (`#2a2420`)
 * automatically adapts cleanly to Dark Chalkboard mode (`var(--ll-ink)`).
 */
export function resolveAdaptiveColor(color: string, darkMode: boolean): string {
  const norm = color.trim().toLowerCase()
  if (darkMode) {
    if (norm === "#2a2420" || norm === "#1f1826" || norm === "#262c24") return "var(--ll-ink)"
    if (norm === "#2c4f9e") return "var(--ll-ink-you)"
    if (norm === "#f8f5ee") return "var(--ll-paper)"
    if (norm === "#fbf6e9") return "var(--ll-card)"
    if (norm === "#f4f7ef") return "var(--ll-graph)"
    if (norm === "#dfe9d8") return "var(--ll-check)"
    if (norm === "#f8f2de") return "var(--ll-pad)"
    if (norm === "#dcc8a3") return "var(--ll-kraft)"
  }
  return color
}
