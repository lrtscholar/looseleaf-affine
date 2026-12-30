import type { EdgelessElement, ElementId, Viewport, XYWH } from "@/api/types"
import type { SmartGuide } from "@/features/edgeless/types"

export const GRID_SIZE = 20
export const MIN_ZOOM = 0.1
export const MAX_ZOOM = 4.0

export function createId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID()
  }
  return `el-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`
}

export function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v))
}

export function normalizeXYWH(r: XYWH): XYWH {
  const x = r.w >= 0 ? r.x : r.x + r.w
  const y = r.h >= 0 ? r.y : r.y + r.h
  return { x, y, w: Math.abs(r.w), h: Math.abs(r.h) }
}

export function rectCenter(r: XYWH): [number, number] {
  const n = normalizeXYWH(r)
  return [n.x + n.w * 0.5, n.y + n.h * 0.5]
}

export function rectContainsPoint(r: XYWH, x: number, y: number): boolean {
  const n = normalizeXYWH(r)
  return x >= n.x && x <= n.x + n.w && y >= n.y && y <= n.y + n.h
}

export function rectsIntersect(a: XYWH, b: XYWH): boolean {
  const na = normalizeXYWH(a)
  const nb = normalizeXYWH(b)
  return (
    na.x <= nb.x + nb.w &&
    na.x + na.w >= nb.x &&
    na.y <= nb.y + nb.h &&
    na.y + na.h >= nb.y
  )
}

export function unionBounds(a: XYWH, b: XYWH): XYWH {
  const na = normalizeXYWH(a)
  const nb = normalizeXYWH(b)
  const minX = Math.min(na.x, nb.x)
  const minY = Math.min(na.y, nb.y)
  const maxX = Math.max(na.x + na.w, nb.x + nb.w)
  const maxY = Math.max(na.y + na.h, nb.y + nb.h)
  return { x: minX, y: minY, w: maxX - minX, h: maxY - minY }
}

export function rotatePoint(
  pt: [number, number],
  center: [number, number],
  radians: number,
): [number, number] {
  const c = Math.cos(radians)
  const s = Math.sin(radians)
  const dx = pt[0] - center[0]
  const dy = pt[1] - center[1]
  return [center[0] + dx * c - dy * s, center[1] + dx * s + dy * c]
}

export function inverseRotatePoint(
  pt: [number, number],
  center: [number, number],
  radians: number,
): [number, number] {
  return rotatePoint(pt, center, -radians)
}

export function rotatedRectBounds(r: XYWH, deg: number): XYWH {
  const n = normalizeXYWH(r)
  if (Math.abs(deg) < 1e-4) return n
  const rad = (deg * Math.PI) / 180
  const center = rectCenter(n)
  const corners: [number, number][] = [
    [n.x, n.y],
    [n.x + n.w, n.y],
    [n.x + n.w, n.y + n.h],
    [n.x, n.y + n.h],
  ]
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (const c of corners) {
    const [rx, ry] = rotatePoint(c, center, rad)
    if (rx < minX) minX = rx
    if (ry < minY) minY = ry
    if (rx > maxX) maxX = rx
    if (ry > maxY) maxY = ry
  }
  return { x: minX, y: minY, w: maxX - minX, h: maxY - minY }
}

export function elementBounds(el: EdgelessElement): XYWH {
  if (el.kind.type === "brush" || el.kind.type === "highlighter") {
    const pts = el.kind.points
    if (pts.length > 0) {
      const pad = Math.max(4, el.kind.strokeWidth * 0.6)
      let minX = Infinity
      let minY = Infinity
      let maxX = -Infinity
      let maxY = -Infinity
      for (const p of pts) {
        if (p[0] < minX) minX = p[0]
        if (p[1] < minY) minY = p[1]
        if (p[0] > maxX) maxX = p[0]
        if (p[1] > maxY) maxY = p[1]
      }
      return {
        x: minX - pad,
        y: minY - pad,
        w: Math.max(8, maxX - minX + pad * 2),
        h: Math.max(8, maxY - minY + pad * 2),
      }
    }
  }
  return rotatedRectBounds(el.xywh, el.rotate)
}

export function combinedBounds(elements: readonly EdgelessElement[]): XYWH | null {
  let acc: XYWH | null = null
  for (const el of elements) {
    const b = elementBounds(el)
    acc = acc ? unionBounds(acc, b) : b
  }
  return acc
}

export function screenToWorld(
  sx: number,
  sy: number,
  viewport: Viewport,
): [number, number] {
  return [sx / viewport.zoom + viewport.x, sy / viewport.zoom + viewport.y]
}

export function worldToScreen(
  wx: number,
  wy: number,
  viewport: Viewport,
): [number, number] {
  return [(wx - viewport.x) * viewport.zoom, (wy - viewport.y) * viewport.zoom]
}

export function zoomAroundScreenPoint(
  viewport: Viewport,
  nextZoomRaw: number,
  sx: number,
  sy: number,
): Viewport {
  const nextZoom = clamp(nextZoomRaw, MIN_ZOOM, MAX_ZOOM)
  const [wx, wy] = screenToWorld(sx, sy, viewport)
  return {
    x: wx - sx / nextZoom,
    y: wy - sy / nextZoom,
    zoom: nextZoom,
  }
}

export function fitBoundsInViewport(
  bounds: XYWH,
  stageW: number,
  stageH: number,
  padding = 88,
): Viewport {
  const b = normalizeXYWH(bounds)
  const availW = Math.max(120, stageW - padding * 2)
  const availH = Math.max(120, stageH - padding * 2)
  const zoom = clamp(
    Math.min(availW / Math.max(b.w, 1), availH / Math.max(b.h, 1), 1.5),
    MIN_ZOOM,
    MAX_ZOOM,
  )
  const cx = b.x + b.w * 0.5
  const cy = b.y + b.h * 0.5
  return {
    x: cx - stageW / (2 * zoom),
    y: cy - stageH / (2 * zoom),
    zoom,
  }
}

export function snapValue(v: number, step = GRID_SIZE): number {
  return Math.round(v / step) * step
}

export function computeSmartGuides(
  moving: XYWH,
  others: readonly XYWH[],
  threshold = 6,
): { dx: number; dy: number; guides: SmartGuide[] } {
  const m = normalizeXYWH(moving)
  const mX = [m.x, m.x + m.w * 0.5, m.x + m.w]
  const mY = [m.y, m.y + m.h * 0.5, m.y + m.h]

  let bestDx = 0
  let bestXDist = threshold + 1
  let bestXPos: number | null = null
  let bestXOther: XYWH | null = null

  let bestDy = 0
  let bestYDist = threshold + 1
  let bestYPos: number | null = null
  let bestYOther: XYWH | null = null

  for (const raw of others) {
    const o = normalizeXYWH(raw)
    const oX = [o.x, o.x + o.w * 0.5, o.x + o.w]
    const oY = [o.y, o.y + o.h * 0.5, o.y + o.h]

    for (const mx of mX) {
      for (const ox of oX) {
        const d = Math.abs(ox - mx)
        if (d < bestXDist) {
          bestXDist = d
          bestDx = ox - mx
          bestXPos = ox
          bestXOther = o
        }
      }
    }

    for (const my of mY) {
      for (const oy of oY) {
        const d = Math.abs(oy - my)
        if (d < bestYDist) {
          bestYDist = d
          bestDy = oy - my
          bestYPos = oy
          bestYOther = o
        }
      }
    }
  }

  const guides: SmartGuide[] = []
  if (bestXPos !== null && bestXOther) {
    const top = Math.min(m.y + bestDy, bestXOther.y) - 24
    const bottom = Math.max(m.y + m.h + bestDy, bestXOther.y + bestXOther.h) + 24
    guides.push({ orientation: "v", pos: bestXPos, from: top, to: bottom })
  }
  if (bestYPos !== null && bestYOther) {
    const left = Math.min(m.x + bestDx, bestYOther.x) - 24
    const right = Math.max(m.x + m.w + bestDx, bestYOther.x + bestYOther.w) + 24
    guides.push({ orientation: "h", pos: bestYPos, from: left, to: right })
  }

  return {
    dx: bestXPos !== null ? bestDx : 0,
    dy: bestYPos !== null ? bestDy : 0,
    guides,
  }
}

/**
 * Return IDs of all non-frame elements whose bounding center lies inside `frame`
 * (mirrors `crates/la-canvas/src/frames.rs`).
 */
export function frameCapturedElementIds(
  frame: EdgelessElement,
  allElements: readonly EdgelessElement[],
): ElementId[] {
  if (frame.kind.type !== "frame") return []
  const frameRect = normalizeXYWH(frame.xywh)
  const center = rectCenter(frameRect)
  const rad = (frame.rotate * Math.PI) / 180
  const captured: ElementId[] = []
  for (const el of allElements) {
    if (el.id === frame.id || el.kind.type === "frame" || el.kind.type === "group") {
      continue
    }
    const elCenter = rectCenter(elementBounds(el))
    const localCenter =
      Math.abs(rad) > 1e-6 ? inverseRotatePoint(elCenter, center, rad) : elCenter
    if (rectContainsPoint(frameRect, localCenter[0], localCenter[1])) {
      captured.push(el.id)
    }
  }
  return captured
}

/**
 * Return all Frame elements sorted in presentation slide order
 * (mirrors `crates/la-canvas/src/frames.rs`: order, y, x, id).
 */
export function orderedPresentationFrames(
  elements: readonly EdgelessElement[],
): EdgelessElement[] {
  return elements
    .filter((el) => el.kind.type === "frame")
    .sort((a, b) => {
      const oa = a.kind.type === "frame" ? a.kind.order : 0
      const ob = b.kind.type === "frame" ? b.kind.order : 0
      if (oa !== ob) return oa - ob
      if (a.xywh.y !== b.xywh.y) return a.xywh.y - b.xywh.y
      if (a.xywh.x !== b.xywh.x) return a.xywh.x - b.xywh.x
      return a.id.localeCompare(b.id)
    })
}

export function pointToSegmentDist(
  px: number,
  py: number,
  ax: number,
  ay: number,
  bx: number,
  by: number,
): number {
  const dx = bx - ax
  const dy = by - ay
  const lenSq = dx * dx + dy * dy
  const t = lenSq > 1e-9 ? clamp(((px - ax) * dx + (py - ay) * dy) / lenSq, 0, 1) : 0
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy))
}

export function strokeIntersectsCircle(
  el: EdgelessElement,
  cx: number,
  cy: number,
  radius: number,
): boolean {
  if (el.kind.type !== "brush" && el.kind.type !== "highlighter") return false
  const pts = el.kind.points
  if (pts.length === 0) return false
  const reach = radius + el.kind.strokeWidth * 0.5
  const b = elementBounds(el)
  if (cx < b.x - reach || cx > b.x + b.w + reach || cy < b.y - reach || cy > b.y + b.h + reach) {
    return false
  }
  if (pts.length === 1) {
    return Math.hypot(cx - pts[0][0], cy - pts[0][1]) <= reach
  }
  for (let i = 1; i < pts.length; i++) {
    if (pointToSegmentDist(cx, cy, pts[i - 1][0], pts[i - 1][1], pts[i][0], pts[i][1]) <= reach) {
      return true
    }
  }
  return false
}
