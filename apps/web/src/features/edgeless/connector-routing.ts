import type {
  ConnectorEndpoint,
  ConnectorMode,
  EdgelessElement,
  PointStyle,
  XYWH,
} from "@/api/types"
import {
  clamp,
  elementBounds,
  inverseRotatePoint,
  normalizeXYWH,
  rectCenter,
  rotatePoint,
} from "@/features/edgeless/geometry"

export type AnchorFace = "north" | "south" | "east" | "west" | "auto"

export interface RoutedConnectorResult {
  start: [number, number]
  end: [number, number]
  startFace: AnchorFace
  endFace: AnchorFace
  mode: ConnectorMode
  waypoints: [number, number][]
  svgPath: string
  labelPosition: [number, number]
  startAngle: number
  endAngle: number
}

export const MAGNETIC_ANCHORS: readonly {
  id: Exclude<AnchorFace, "auto">
  anchor: [number, number]
}[] = [
  { id: "north", anchor: [0.5, 0] },
  { id: "east", anchor: [1, 0.5] },
  { id: "south", anchor: [0.5, 1] },
  { id: "west", anchor: [0, 0.5] },
]

const DEFAULT_STUB = 24
const OBSTACLE_CLEARANCE = 16

function faceNormal(face: AnchorFace): [number, number] {
  switch (face) {
    case "north":
      return [0, -1]
    case "south":
      return [0, 1]
    case "east":
      return [1, 0]
    case "west":
      return [-1, 0]
    case "auto":
      return [0, 0]
  }
}

function vectorToCardinal(dx: number, dy: number): AnchorFace {
  if (Math.abs(dx) >= Math.abs(dy)) {
    return dx >= 0 ? "east" : "west"
  }
  return dy >= 0 ? "south" : "north"
}

export function anchorPortPoint(
  bounds: XYWH,
  face: AnchorFace,
  toward: [number, number],
): [[number, number], AnchorFace] {
  const r = normalizeXYWH(bounds)
  const c = rectCenter(r)
  const resolved =
    face === "auto" ? vectorToCardinal(toward[0] - c[0], toward[1] - c[1]) : face
  switch (resolved) {
    case "north":
      return [[c[0], r.y], "north"]
    case "south":
      return [[c[0], r.y + r.h], "south"]
    case "east":
      return [[r.x + r.w, c[1]], "east"]
    case "west":
      return [[r.x, c[1]], "west"]
    default:
      return [c, "auto"]
  }
}

export function getElementAnchorWorldPoint(
  el: EdgelessElement,
  anchor: [number, number],
): [number, number] {
  const r = normalizeXYWH(el.xywh)
  const local: [number, number] = [r.x + anchor[0] * r.w, r.y + anchor[1] * r.h]
  if (Math.abs(el.rotate) < 1e-4 || el.kind.type === "mindmap") return local
  return rotatePoint(local, rectCenter(r), (el.rotate * Math.PI) / 180)
}

function resolveElementPort(
  el: EdgelessElement,
  anchor: [number, number],
  towardWorld: [number, number],
): [[number, number], AnchorFace] {
  const usesWorldBounds =
    el.kind.type === "mindmap" || el.kind.type === "brush" || el.kind.type === "highlighter"
  const localRect = usesWorldBounds ? elementBounds(el) : normalizeXYWH(el.xywh)
  const center = rectCenter(localRect)
  const rotRad = usesWorldBounds ? 0 : (el.rotate * Math.PI) / 180
  const towardLocal =
    Math.abs(rotRad) > 1e-6 ? inverseRotatePoint(towardWorld, center, rotRad) : towardWorld

  const [ax, ay] = anchor
  const isAuto =
    !Number.isFinite(ax) ||
    !Number.isFinite(ay) ||
    (Math.abs(ax - 0.5) <= 0.05 && Math.abs(ay - 0.5) <= 0.05)

  let localPt: [number, number]
  let localFace: AnchorFace

  if (isAuto) {
    ;[localPt, localFace] = anchorPortPoint(localRect, "auto", towardLocal)
  } else {
    const cx = clamp(ax, 0, 1)
    const cy = clamp(ay, 0, 1)
    if (cy <= 0.05) {
      localPt = [localRect.x + cx * localRect.w, localRect.y]
      localFace = "north"
    } else if (cy >= 0.95) {
      localPt = [localRect.x + cx * localRect.w, localRect.y + localRect.h]
      localFace = "south"
    } else if (cx >= 0.95) {
      localPt = [localRect.x + localRect.w, localRect.y + cy * localRect.h]
      localFace = "east"
    } else if (cx <= 0.05) {
      localPt = [localRect.x, localRect.y + cy * localRect.h]
      localFace = "west"
    } else {
      const dN = cy
      const dS = 1 - cy
      const dW = cx
      const dE = 1 - cx
      const minD = Math.min(dN, dS, dW, dE)
      if (minD === dN) {
        localPt = [localRect.x + cx * localRect.w, localRect.y]
        localFace = "north"
      } else if (minD === dS) {
        localPt = [localRect.x + cx * localRect.w, localRect.y + localRect.h]
        localFace = "south"
      } else if (minD === dE) {
        localPt = [localRect.x + localRect.w, localRect.y + cy * localRect.h]
        localFace = "east"
      } else {
        localPt = [localRect.x, localRect.y + cy * localRect.h]
        localFace = "west"
      }
    }
  }

  if (Math.abs(rotRad) > 1e-6) {
    const worldPt = rotatePoint(localPt, center, rotRad)
    const [nx, ny] = faceNormal(localFace)
    const cos = Math.cos(rotRad)
    const sin = Math.sin(rotRad)
    return [worldPt, vectorToCardinal(nx * cos - ny * sin, nx * sin + ny * cos)]
  }
  return [localPt, localFace]
}

function evalCubicBezier(
  p0: [number, number],
  p1: [number, number],
  p2: [number, number],
  p3: [number, number],
  t: number,
): [number, number] {
  const u = 1 - t
  const uu = u * u
  const tt = t * t
  return [
    uu * u * p0[0] + 3 * uu * t * p1[0] + 3 * u * tt * p2[0] + tt * t * p3[0],
    uu * u * p0[1] + 3 * uu * t * p1[1] + 3 * u * tt * p2[1] + tt * t * p3[1],
  ]
}

function polylineMidpoint(pts: readonly [number, number][]): [number, number] {
  if (pts.length === 0) return [0, 0]
  if (pts.length === 1) return pts[0]
  let total = 0
  for (let i = 1; i < pts.length; i++) {
    total += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1])
  }
  if (total < 1e-6) return pts[0]
  const half = total * 0.5
  let acc = 0
  for (let i = 1; i < pts.length; i++) {
    const segLen = Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1])
    if (acc + segLen >= half && segLen > 1e-6) {
      const f = (half - acc) / segLen
      return [
        pts[i - 1][0] + (pts[i][0] - pts[i - 1][0]) * f,
        pts[i - 1][1] + (pts[i][1] - pts[i - 1][1]) * f,
      ]
    }
    acc += segLen
  }
  return pts[pts.length - 1]
}

function segmentIntersectsRect(a: [number, number], b: [number, number], rect: XYWH): boolean {
  const r = normalizeXYWH(rect)
  if (r.w <= 0 || r.h <= 0) return false
  const dx = b[0] - a[0]
  const dy = b[1] - a[1]
  let t0 = 0
  let t1 = 1
  const checks: [number, number][] = [
    [-dx, a[0] - r.x],
    [dx, r.x + r.w - a[0]],
    [-dy, a[1] - r.y],
    [dy, r.y + r.h - a[1]],
  ]
  for (const [p, q] of checks) {
    if (Math.abs(p) < 1e-9) {
      if (q < 0) return false
    } else {
      const rv = q / p
      if (p < 0) {
        if (rv > t1) return false
        if (rv > t0) t0 = rv
      } else {
        if (rv < t0) return false
        if (rv < t1) t1 = rv
      }
    }
  }
  return t0 <= t1
}

function simplifyOrthogonal(raw: readonly [number, number][]): [number, number][] {
  const dedup: [number, number][] = []
  for (const p of raw) {
    const last = dedup[dedup.length - 1]
    if (last && Math.abs(p[0] - last[0]) < 0.01 && Math.abs(p[1] - last[1]) < 0.01) continue
    dedup.push(p)
  }
  let changed = true
  let pts = dedup
  while (changed && pts.length >= 3) {
    changed = false
    const next: [number, number][] = [pts[0]]
    for (let i = 1; i < pts.length - 1; i++) {
      const prev = next[next.length - 1]
      const curr = pts[i]
      const after = pts[i + 1]
      const sameX = Math.abs(prev[0] - curr[0]) < 0.01 && Math.abs(curr[0] - after[0]) < 0.01
      const sameY = Math.abs(prev[1] - curr[1]) < 0.01 && Math.abs(curr[1] - after[1]) < 0.01
      if (sameX || sameY) {
        changed = true
      } else {
        next.push(curr)
      }
    }
    next.push(pts[pts.length - 1])
    pts = next
  }
  return pts.length === 1 ? [pts[0], pts[0]] : pts
}

function routeOrthogonal(
  start: [number, number],
  end: [number, number],
  startFace: AnchorFace,
  endFace: AnchorFace,
  sourceBounds: XYWH | null,
  targetBounds: XYWH | null,
  obstacles: readonly XYWH[],
): [number, number][] {
  const dist = Math.hypot(end[0] - start[0], end[1] - start[1])
  const stub = dist < DEFAULT_STUB * 2 && obstacles.length === 0 ? Math.max(8, dist * 0.4) : DEFAULT_STUB
  const [snx, sny] = faceNormal(startFace)
  const [enx, eny] = faceNormal(endFace)
  const p1: [number, number] = [start[0] + snx * stub, start[1] + sny * stub]
  const p2: [number, number] = [end[0] + enx * stub, end[1] + eny * stub]
  const midX = (p1[0] + p2[0]) * 0.5
  const midY = (p1[1] + p2[1]) * 0.5

  const candidates: [number, number][][] = [
    [start, p1, [midX, p1[1]], [midX, p2[1]], p2, end],
    [start, p1, [p1[0], midY], [p2[0], midY], p2, end],
    [start, p1, [p2[0], p1[1]], p2, end],
    [start, p1, [p1[0], p2[1]], p2, end],
  ]

  if (Math.abs(start[1] - end[1]) < 1 && (startFace === "east" || startFace === "west")) {
    candidates.push([start, end])
  }
  if (Math.abs(start[0] - end[0]) < 1 && (startFace === "north" || startFace === "south")) {
    candidates.push([start, end])
  }

  const allBoxes: XYWH[] = [...obstacles]
  if (sourceBounds) allBoxes.push(sourceBounds)
  if (targetBounds) allBoxes.push(targetBounds)

  for (const b of allBoxes) {
    const nb = normalizeXYWH(b)
    candidates.push([start, p1, [p1[0], nb.y - OBSTACLE_CLEARANCE], [p2[0], nb.y - OBSTACLE_CLEARANCE], p2, end])
    candidates.push([
      start,
      p1,
      [p1[0], nb.y + nb.h + OBSTACLE_CLEARANCE],
      [p2[0], nb.y + nb.h + OBSTACLE_CLEARANCE],
      p2,
      end,
    ])
    candidates.push([start, p1, [nb.x - OBSTACLE_CLEARANCE, p1[1]], [nb.x - OBSTACLE_CLEARANCE, p2[1]], p2, end])
    candidates.push([
      start,
      p1,
      [nb.x + nb.w + OBSTACLE_CLEARANCE, p1[1]],
      [nb.x + nb.w + OBSTACLE_CLEARANCE, p2[1]],
      p2,
      end,
    ])
  }

  const paddedObstacles = obstacles.map((o) => {
    const n = normalizeXYWH(o)
    return { x: n.x - 6, y: n.y - 6, w: n.w + 12, h: n.h + 12 }
  })
  const endpointBoxes = [sourceBounds, targetBounds]
    .filter((b): b is XYWH => b !== null)
    .map((b) => {
      const n = normalizeXYWH(b)
      return { x: n.x + 1, y: n.y + 1, w: Math.max(1, n.w - 2), h: Math.max(1, n.h - 2) }
    })

  let bestPts = simplifyOrthogonal(candidates[0])
  let bestScore = Infinity

  for (const raw of candidates) {
    const pts = simplifyOrthogonal(raw)
    if (pts.length < 2) continue
    let intersections = 0
    let totalLen = 0
    let diagPenalty = 0
    for (let i = 0; i < pts.length - 1; i++) {
      const a = pts[i]
      const b = pts[i + 1]
      const dx = b[0] - a[0]
      const dy = b[1] - a[1]
      const segLen = Math.hypot(dx, dy)
      totalLen += segLen
      if (segLen < 1e-4) continue
      if (Math.abs(dx) > 0.5 && Math.abs(dy) > 0.5) diagPenalty += 5_000_000
      for (const ob of paddedObstacles) {
        if (segmentIntersectsRect(a, b, ob)) intersections++
      }
      if (i > 0 && i + 1 < pts.length - 1) {
        for (const eb of endpointBoxes) {
          if (segmentIntersectsRect(a, b, eb)) intersections++
        }
      }
    }
    let dirPenalty = 0
    const d0x = pts[1][0] - pts[0][0]
    const d0y = pts[1][1] - pts[0][1]
    if (d0x * snx + d0y * sny < -0.5) dirPenalty += 50_000
    const last = pts.length - 1
    const dlx = pts[last - 1][0] - pts[last][0]
    const dly = pts[last - 1][1] - pts[last][1]
    if (dlx * enx + dly * eny < -0.5) dirPenalty += 50_000

    const bends = Math.max(0, pts.length - 2)
    const score = intersections * 1_000_000 + diagPenalty + dirPenalty + totalLen + bends * 28
    if (score < bestScore) {
      bestScore = score
      bestPts = pts
    }
  }
  return bestPts
}

function roundedOrthogonalPath(pts: readonly [number, number][], cornerRadius = 8): string {
  if (pts.length === 0) return ""
  if (pts.length <= 2) {
    return `M ${pts[0][0].toFixed(1)} ${pts[0][1].toFixed(1)} L ${pts[pts.length - 1][0].toFixed(1)} ${pts[pts.length - 1][1].toFixed(1)}`
  }
  let d = `M ${pts[0][0].toFixed(1)} ${pts[0][1].toFixed(1)}`
  for (let i = 1; i < pts.length - 1; i++) {
    const prev = pts[i - 1]
    const curr = pts[i]
    const next = pts[i + 1]
    const len1 = Math.hypot(curr[0] - prev[0], curr[1] - prev[1])
    const len2 = Math.hypot(next[0] - curr[0], next[1] - curr[1])
    const r = Math.min(cornerRadius, len1 * 0.45, len2 * 0.45)
    if (r < 0.5) {
      d += ` L ${curr[0].toFixed(1)} ${curr[1].toFixed(1)}`
    } else {
      const ax = curr[0] - ((curr[0] - prev[0]) / len1) * r
      const ay = curr[1] - ((curr[1] - prev[1]) / len1) * r
      const bx = curr[0] + ((next[0] - curr[0]) / len2) * r
      const by = curr[1] + ((next[1] - curr[1]) / len2) * r
      d += ` L ${ax.toFixed(1)} ${ay.toFixed(1)} Q ${curr[0].toFixed(1)} ${curr[1].toFixed(1)} ${bx.toFixed(1)} ${by.toFixed(1)}`
    }
  }
  const end = pts[pts.length - 1]
  d += ` L ${end[0].toFixed(1)} ${end[1].toFixed(1)}`
  return d
}

export function routeConnectorEndpoints(
  mode: ConnectorMode,
  source: ConnectorEndpoint,
  target: ConnectorEndpoint,
  elementsById: Readonly<Record<string, EdgelessElement>>,
  selfId?: string,
): RoutedConnectorResult {
  const srcEl = source.kind === "element" ? elementsById[source.elementId] : undefined
  const tgtEl = target.kind === "element" ? elementsById[target.elementId] : undefined

  const fallbackTgt: [number, number] =
    target.kind === "point"
      ? [target.x, target.y]
      : tgtEl
        ? rectCenter(elementBounds(tgtEl))
        : [100, 0]
  const fallbackSrc: [number, number] =
    source.kind === "point"
      ? [source.x, source.y]
      : srcEl
        ? rectCenter(elementBounds(srcEl))
        : [0, 0]

  const [start, startFace]: [[number, number], AnchorFace] =
    source.kind === "element" && srcEl
      ? resolveElementPort(srcEl, source.anchor, fallbackTgt)
      : [
          fallbackSrc,
          vectorToCardinal(fallbackTgt[0] - fallbackSrc[0], fallbackTgt[1] - fallbackSrc[1]),
        ]

  const [end, endFace]: [[number, number], AnchorFace] =
    target.kind === "element" && tgtEl
      ? resolveElementPort(tgtEl, target.anchor, start)
      : [fallbackTgt, vectorToCardinal(start[0] - fallbackTgt[0], start[1] - fallbackTgt[1])]

  if (mode === "straight") {
    const angle = Math.atan2(end[1] - start[1], end[0] - start[0])
    const waypoints: [number, number][] = [start, end]
    return {
      start,
      end,
      startFace,
      endFace,
      mode,
      waypoints,
      svgPath: `M ${start[0].toFixed(1)} ${start[1].toFixed(1)} L ${end[0].toFixed(1)} ${end[1].toFixed(1)}`,
      labelPosition: [(start[0] + end[0]) * 0.5, (start[1] + end[1]) * 0.5],
      startAngle: angle,
      endAngle: angle,
    }
  }

  if (mode === "curve") {
    const dist = Math.hypot(end[0] - start[0], end[1] - start[1])
    const handle = clamp(dist * 0.42, 32, 180)
    const [snx, sny] = faceNormal(startFace)
    const [enx, eny] = faceNormal(endFace)
    const cp1: [number, number] = [start[0] + snx * handle, start[1] + sny * handle]
    const cp2: [number, number] = [end[0] + enx * handle, end[1] + eny * handle]
    const waypoints: [number, number][] = [start, cp1, cp2, end]
    const mid = evalCubicBezier(start, cp1, cp2, end, 0.5)
    const startAngle = Math.atan2(cp1[1] - start[1], cp1[0] - start[0])
    const endAngle = Math.atan2(end[1] - cp2[1], end[0] - cp2[0])
    return {
      start,
      end,
      startFace,
      endFace,
      mode,
      waypoints,
      svgPath: `M ${start[0].toFixed(1)} ${start[1].toFixed(1)} C ${cp1[0].toFixed(1)} ${cp1[1].toFixed(1)}, ${cp2[0].toFixed(1)} ${cp2[1].toFixed(1)}, ${end[0].toFixed(1)} ${end[1].toFixed(1)}`,
      labelPosition: mid,
      startAngle,
      endAngle,
    }
  }

  // Orthogonal routing with obstacle avoidance
  const obstacles: XYWH[] = []
  for (const el of Object.values(elementsById)) {
    if (
      el.id === selfId ||
      el.id === srcEl?.id ||
      el.id === tgtEl?.id ||
      el.kind.type === "frame" ||
      el.kind.type === "group" ||
      el.kind.type === "connector" ||
      el.kind.type === "brush" ||
      el.kind.type === "highlighter"
    ) {
      continue
    }
    obstacles.push(elementBounds(el))
  }

  const waypoints = routeOrthogonal(
    start,
    end,
    startFace,
    endFace,
    srcEl ? elementBounds(srcEl) : null,
    tgtEl ? elementBounds(tgtEl) : null,
    obstacles,
  )
  const startAngle =
    waypoints.length >= 2
      ? Math.atan2(waypoints[1][1] - waypoints[0][1], waypoints[1][0] - waypoints[0][0])
      : 0
  const last = waypoints.length - 1
  const endAngle =
    waypoints.length >= 2
      ? Math.atan2(
          waypoints[last][1] - waypoints[last - 1][1],
          waypoints[last][0] - waypoints[last - 1][0],
        )
      : 0

  return {
    start,
    end,
    startFace,
    endFace,
    mode,
    waypoints,
    svgPath: roundedOrthogonalPath(waypoints, 8),
    labelPosition: polylineMidpoint(waypoints),
    startAngle,
    endAngle,
  }
}

export function buildEndpointHeadSvg(
  style: PointStyle,
  tip: [number, number],
  angleRad: number,
  strokeWidth: number,
): { path: string; filled: boolean } | null {
  if (style === "none") return null
  const sz = Math.max(8, 5 + strokeWidth * 2.4)
  const cos = Math.cos(angleRad)
  const sin = Math.sin(angleRad)
  const pt = (lx: number, ly: number): string =>
    `${(tip[0] + lx * cos - ly * sin).toFixed(1)} ${(tip[1] + lx * sin + ly * cos).toFixed(1)}`

  if (style === "arrow") {
    return {
      path: `M ${pt(-sz, -sz * 0.55)} L ${pt(0, 0)} L ${pt(-sz, sz * 0.55)}`,
      filled: false,
    }
  }
  if (style === "triangle") {
    return {
      path: `M ${pt(0, 0)} L ${pt(-sz * 1.1, -sz * 0.55)} L ${pt(-sz * 1.1, sz * 0.55)} Z`,
      filled: true,
    }
  }
  if (style === "diamond") {
    return {
      path: `M ${pt(0, 0)} L ${pt(-sz * 0.65, -sz * 0.45)} L ${pt(-sz * 1.3, 0)} L ${pt(-sz * 0.65, sz * 0.45)} Z`,
      filled: true,
    }
  }
  // circle
  const r = sz * 0.42
  const cx = tip[0] - r * cos
  const cy = tip[1] - r * sin
  return {
    path: `M ${(cx - r).toFixed(1)} ${cy.toFixed(1)} a ${r.toFixed(1)} ${r.toFixed(1)} 0 1 0 ${(r * 2).toFixed(1)} 0 a ${r.toFixed(1)} ${r.toFixed(1)} 0 1 0 ${(-r * 2).toFixed(1)} 0`,
    filled: true,
  }
}

export function waypointsBounds(waypoints: readonly [number, number][]): XYWH {
  if (waypoints.length === 0) return { x: 0, y: 0, w: 1, h: 1 }
  let minX = waypoints[0][0]
  let minY = waypoints[0][1]
  let maxX = waypoints[0][0]
  let maxY = waypoints[0][1]
  for (let i = 1; i < waypoints.length; i++) {
    minX = Math.min(minX, waypoints[i][0])
    minY = Math.min(minY, waypoints[i][1])
    maxX = Math.max(maxX, waypoints[i][0])
    maxY = Math.max(maxY, waypoints[i][1])
  }
  return {
    x: minX,
    y: minY,
    w: Math.max(1, maxX - minX),
    h: Math.max(1, maxY - minY),
  }
}
