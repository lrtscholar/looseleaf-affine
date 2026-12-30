import * as React from "react"

import { rpcExpect } from "@/api/client"
import type { LinkGraph, LinkGraphNode } from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { useWorkspace } from "@/store/workspaceStore"

interface PositionedNode extends LinkGraphNode {
  x: number
  y: number
}

function computeForceLayout(graph: LinkGraph, width: number, height: number): PositionedNode[] {
  const cx = width / 2
  const cy = height / 2
  const count = graph.nodes.length
  if (count === 0) return []

  const radius = Math.min(width, height) * 0.40
  const nodes: PositionedNode[] = graph.nodes.map((node, i) => {
    const angle = (i / Math.max(1, count)) * Math.PI * 2 - Math.PI / 2
    const ring = node.inDegree + node.outDegree === 0 ? 1.12 : 0.86
    return {
      ...node,
      x: cx + Math.cos(angle) * radius * ring * 1.25,
      y: cy + Math.sin(angle) * radius * ring,
    }
  })

  const byId = new Map(nodes.map((n) => [n.docId, n]))
  const vx = new Map(nodes.map((n) => [n.docId, 0]))
  const vy = new Map(nodes.map((n) => [n.docId, 0]))

  // Deterministic lightweight spring-electric relaxation
  const iterations = Math.min(140, 70 + count * 6)
  for (let iter = 0; iter < iterations; iter++) {
    // Repulsion between all pairs
    for (let i = 0; i < nodes.length; i++) {
      for (let j = i + 1; j < nodes.length; j++) {
        const a = nodes[i]
        const b = nodes[j]
        const dx = b.x - a.x
        const dy = b.y - a.y
        const distSq = dx * dx + dy * dy + 24
        const dist = Math.sqrt(distSq)
        const force = 18000 / distSq
        const fx = (dx / dist) * force
        const fy = (dy / dist) * force
        vx.set(a.docId, (vx.get(a.docId) ?? 0) - fx)
        vy.set(a.docId, (vy.get(a.docId) ?? 0) - fy)
        vx.set(b.docId, (vx.get(b.docId) ?? 0) + fx)
        vy.set(b.docId, (vy.get(b.docId) ?? 0) + fy)
      }
    }

    // Spring attraction along edges
    for (const edge of graph.edges) {
      const src = byId.get(edge.sourceDocId)
      const dst = byId.get(edge.targetDocId)
      if (!src || !dst) continue
      const dx = dst.x - src.x
      const dy = dst.y - src.y
      const dist = Math.sqrt(dx * dx + dy * dy) || 1
      const targetLen = 210
      const force = (dist - targetLen) * 0.024
      const fx = (dx / dist) * force
      const fy = (dy / dist) * force
      vx.set(src.docId, (vx.get(src.docId) ?? 0) + fx)
      vy.set(src.docId, (vy.get(src.docId) ?? 0) + fy)
      vx.set(dst.docId, (vx.get(dst.docId) ?? 0) - fx)
      vy.set(dst.docId, (vy.get(dst.docId) ?? 0) - fy)
    }

    // Gentle gravity toward center + damping
    for (const n of nodes) {
      const nvx = ((vx.get(n.docId) ?? 0) + (cx - n.x) * 0.004) * 0.76
      const nvy = ((vy.get(n.docId) ?? 0) + (cy - n.y) * 0.004) * 0.76
      vx.set(n.docId, nvx)
      vy.set(n.docId, nvy)
      n.x = Math.max(115, Math.min(width - 115, n.x + nvx))
      n.y = Math.max(58, Math.min(height - 72, n.y + nvy))
    }
  }

  return nodes
}

export function KnowledgeGraphView(): React.JSX.Element {
  const { activeWorkspaceId, tags, openDoc, docs } = useWorkspace()

  const [graph, setGraph] = React.useState<LinkGraph>({ nodes: [], edges: [] })
  const [loading, setLoading] = React.useState(false)
  const [positioned, setPositioned] = React.useState<PositionedNode[]>([])
  const [tagFilter, setTagFilter] = React.useState<string>("all")
  const [highlightOrphans, setHighlightOrphans] = React.useState(false)
  const [onlyOrphans, setOnlyOrphans] = React.useState(false)
  const [hoveredId, setHoveredId] = React.useState<string | null>(null)
  const [zoom, setZoom] = React.useState(1)
  const [pan, setPan] = React.useState({ x: 0, y: 0 })

  const dragStateRef = React.useRef<
    | { mode: "pan"; startX: number; startY: number; origX: number; origY: number }
    | { mode: "node"; docId: string; moved: boolean }
    | null
  >(null)
  const svgRef = React.useRef<SVGSVGElement | null>(null)

  const CANVAS_W = 920
  const CANVAS_H = 560

  const fetchGraph = React.useCallback(async () => {
    if (!activeWorkspaceId) return
    setLoading(true)
    try {
      const res = await rpcExpect(
        { op: "getLinkGraph", params: { workspaceId: activeWorkspaceId } },
        "linkGraph",
      )
      setGraph(res.value)
      setPositioned(computeForceLayout(res.value, CANVAS_W, CANVAS_H))
    } catch {
      setGraph({ nodes: [], edges: [] })
      setPositioned([])
    } finally {
      setLoading(false)
    }
  }, [activeWorkspaceId])

  React.useEffect(() => {
    void fetchGraph()
  }, [fetchGraph, docs.length])

  const visibleNodes = React.useMemo(() => {
    return positioned.filter((n) => {
      if (tagFilter !== "all" && !n.tags.includes(tagFilter)) return false
      if (onlyOrphans && n.inDegree + n.outDegree > 0) return false
      return true
    })
  }, [positioned, tagFilter, onlyOrphans])

  const visibleIdSet = React.useMemo(() => new Set(visibleNodes.map((n) => n.docId)), [visibleNodes])

  const visibleEdges = React.useMemo(
    () =>
      graph.edges.filter(
        (e) => visibleIdSet.has(e.sourceDocId) && visibleIdSet.has(e.targetDocId),
      ),
    [graph.edges, visibleIdSet],
  )

  const nodeMap = React.useMemo(
    () => new Map(visibleNodes.map((n) => [n.docId, n])),
    [visibleNodes],
  )

  const connectedToHover = React.useMemo(() => {
    if (!hoveredId) return null
    const set = new Set<string>([hoveredId])
    for (const e of visibleEdges) {
      if (e.sourceDocId === hoveredId) set.add(e.targetDocId)
      if (e.targetDocId === hoveredId) set.add(e.sourceDocId)
    }
    return set
  }, [hoveredId, visibleEdges])

  const orphanCount = positioned.filter((n) => n.inDegree + n.outDegree === 0).length

  const clientToSvg = (clientX: number, clientY: number) => {
    const svg = svgRef.current
    if (!svg) return { x: 0, y: 0 }
    const rect = svg.getBoundingClientRect()
    const sx = ((clientX - rect.left) / rect.width) * CANVAS_W
    const sy = ((clientY - rect.top) / rect.height) * CANVAS_H
    return {
      x: (sx - pan.x) / zoom,
      y: (sy - pan.y) / zoom,
    }
  }

  const handleSvgPointerDown = (e: React.PointerEvent<SVGSVGElement>) => {
    if ((e.target as Element).closest("[data-graph-node]")) return
    dragStateRef.current = {
      mode: "pan",
      startX: e.clientX,
      startY: e.clientY,
      origX: pan.x,
      origY: pan.y,
    }
  }

  const handlePointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    const drag = dragStateRef.current
    if (!drag) return
    if (drag.mode === "pan") {
      const svg = svgRef.current
      const scaleX = svg ? CANVAS_W / Math.max(1, svg.getBoundingClientRect().width) : 1
      setPan({
        x: drag.origX + (e.clientX - drag.startX) * scaleX,
        y: drag.origY + (e.clientY - drag.startY) * scaleX,
      })
    } else if (drag.mode === "node") {
      drag.moved = true
      const pt = clientToSvg(e.clientX, e.clientY)
      setPositioned((prev) =>
        prev.map((n) => (n.docId === drag.docId ? { ...n, x: pt.x, y: pt.y } : n)),
      )
    }
  }

  const handlePointerUp = () => {
    dragStateRef.current = null
  }

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-4 p-4 sm:p-6" data-testid="view-graph">
      <Paper stock="graph" tilt={false} className="flex flex-col gap-4 p-5">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Icon name="git-branch" size={24} className="text-ink-you" />
            <div>
              <h1 className="font-script text-3xl leading-none font-bold text-ink">
                Knowledge Graph
              </h1>
              <p className="text-sm text-ink-muted">
                {visibleNodes.length} documents • {visibleEdges.length} links • {orphanCount} orphans
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => setHighlightOrphans((v) => !v)}
              className={cn(
                "inline-flex h-8 items-center gap-1.5 rounded border px-2.5 font-hand text-xs font-bold transition-colors",
                highlightOrphans
                  ? "ll-swipe border-ink text-ink"
                  : "border-line bg-paper text-ink-soft hover:bg-slip",
              )}
              data-testid="graph-highlight-orphans"
            >
              <Icon name="circle-alert" size={14} />
              <span>Highlight Orphans ({orphanCount})</span>
            </button>

            <button
              type="button"
              onClick={() => setOnlyOrphans((v) => !v)}
              className={cn(
                "inline-flex h-8 items-center gap-1.5 rounded border px-2.5 font-hand text-xs font-bold transition-colors",
                onlyOrphans
                  ? "ll-swipe border-ink text-ink"
                  : "border-line bg-paper text-ink-soft hover:bg-slip",
              )}
            >
              <span>Only Orphans</span>
            </button>

            <select
              aria-label="Filter graph by tag"
              value={tagFilter}
              onChange={(e) => setTagFilter(e.target.value)}
              className="h-8 rounded border border-line bg-paper px-2 font-hand text-xs text-ink"
            >
              <option value="all">All Tags</option>
              {tags.map((t) => (
                <option key={t.id} value={t.name}>
                  #{t.name}
                </option>
              ))}
            </select>

            <div className="inline-flex items-center gap-1 rounded border border-line bg-paper px-1.5 py-0.5">
              <button
                type="button"
                onClick={() => setZoom((z) => Math.max(0.4, +(z - 0.15).toFixed(2)))}
                className="rounded p-1 text-ink hover:bg-paper-shade"
                aria-label="Zoom out"
              >
                <Icon name="minus" size={13} />
              </button>
              <span className="ll-num min-w-10 text-center font-hand text-xs font-bold">
                {Math.round(zoom * 100)}%
              </span>
              <button
                type="button"
                onClick={() => setZoom((z) => Math.min(2.5, +(z + 0.15).toFixed(2)))}
                className="rounded p-1 text-ink hover:bg-paper-shade"
                aria-label="Zoom in"
              >
                <Icon name="plus" size={13} />
              </button>
              <button
                type="button"
                onClick={() => {
                  setZoom(1)
                  setPan({ x: 0, y: 0 })
                  setPositioned(computeForceLayout(graph, CANVAS_W, CANVAS_H))
                }}
                className="rounded p-1 text-ink hover:bg-paper-shade"
                title="Reset layout & zoom"
                aria-label="Reset view"
              >
                <Icon name="rotate-cw" size={13} />
              </button>
            </div>
          </div>
        </div>

        {/* Interactive SVG Graph Canvas */}
        <div className="relative overflow-hidden rounded border border-line bg-paper/65">
          {loading ? (
            <div className="flex h-[520px] items-center justify-center gap-2 text-ink-muted">
              <Icon name="loader-circle" size={18} className="animate-spin" />
              <span>Building workspace link graph…</span>
            </div>
          ) : visibleNodes.length === 0 ? (
            <div className="flex h-[420px] flex-col items-center justify-center gap-2 text-ink-muted">
              <Icon name="git-branch" size={32} className="opacity-60" />
              <p className="font-hand text-base font-bold text-ink">
                No documents match this graph filter.
              </p>
            </div>
          ) : (
            <svg
              ref={svgRef}
              viewBox={`0 0 ${CANVAS_W} ${CANVAS_H}`}
              className="h-[520px] w-full cursor-grab touch-none select-none active:cursor-grabbing"
              onPointerDown={handleSvgPointerDown}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
              onPointerLeave={handlePointerUp}
              onWheel={(e) => {
                e.preventDefault()
                const factor = e.deltaY < 0 ? 1.08 : 0.92
                setZoom((z) => Math.max(0.4, Math.min(2.5, +(z * factor).toFixed(2))))
              }}
              data-testid="knowledge-graph-svg"
            >
              <defs>
                <marker
                  id="ll-graph-arrow"
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--ll-ink-you)" />
                </marker>
                <marker
                  id="ll-graph-arrow-embed"
                  viewBox="0 0 10 10"
                  refX="8"
                  refY="5"
                  markerWidth="6"
                  markerHeight="6"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 1.5 L 9 5 L 0 8.5 z" fill="var(--ll-marker)" />
                </marker>
              </defs>

              <g transform={`translate(${pan.x} ${pan.y}) scale(${zoom})`}>
                {/* Directed Link Arrows */}
                {visibleEdges.map((edge, idx) => {
                  const src = nodeMap.get(edge.sourceDocId)
                  const dst = nodeMap.get(edge.targetDocId)
                  if (!src || !dst) return null
                  const dx = dst.x - src.x
                  const dy = dst.y - src.y
                  const len = Math.sqrt(dx * dx + dy * dy) || 1
                  const srcR = 16 + Math.min(10, (src.inDegree + src.outDegree) * 2)
                  const dstR = 18 + Math.min(10, (dst.inDegree + dst.outDegree) * 2)
                  const x1 = src.x + (dx / len) * srcR
                  const y1 = src.y + (dy / len) * srcR
                  const x2 = dst.x - (dx / len) * (dstR + 4)
                  const y2 = dst.y - (dy / len) * (dstR + 4)
                  const mx = (x1 + x2) / 2 - (dy / len) * 18
                  const my = (y1 + y2) / 2 + (dx / len) * 18
                  const dimmed =
                    connectedToHover &&
                    !(
                      edge.sourceDocId === hoveredId || edge.targetDocId === hoveredId
                    )
                  const isEmbed = edge.kind === "embedDoc"
                  return (
                    <path
                      key={`${edge.sourceDocId}-${edge.targetDocId}-${idx}`}
                      d={`M ${x1} ${y1} Q ${mx} ${my} ${x2} ${y2}`}
                      fill="none"
                      stroke={isEmbed ? "var(--ll-marker)" : "var(--ll-ink-you)"}
                      strokeWidth={dimmed ? 1.2 : 2.1}
                      strokeDasharray={isEmbed ? "6 4" : undefined}
                      strokeOpacity={dimmed ? 0.22 : 0.8}
                      markerEnd={
                        isEmbed ? "url(#ll-graph-arrow-embed)" : "url(#ll-graph-arrow)"
                      }
                    />
                  )
                })}

                {/* Hand-drawn Nodes */}
                {visibleNodes.map((node) => {
                  const degree = node.inDegree + node.outDegree
                  const isOrphan = degree === 0
                  const r = 14 + Math.min(11, degree * 2.2)
                  const dimmed = connectedToHover && !connectedToHover.has(node.docId)
                  const fill =
                    highlightOrphans && isOrphan
                      ? "var(--ll-sticky-pink)"
                      : node.isJournal
                        ? "var(--ll-sticky-green)"
                        : node.primaryMode === "edgeless"
                          ? "var(--ll-sticky-blue)"
                          : "var(--ll-sticky-yellow)"
                  const stroke =
                    hoveredId === node.docId
                      ? "var(--ll-marker)"
                      : highlightOrphans && isOrphan
                        ? "var(--ll-red)"
                        : "var(--ll-ink)"

                  return (
                    <g
                      key={node.docId}
                      data-graph-node={node.docId}
                      data-testid={`graph-node-${node.docId}`}
                      transform={`translate(${node.x} ${node.y})`}
                      style={{ cursor: "pointer", opacity: dimmed ? 0.28 : 1 }}
                      onMouseEnter={() => setHoveredId(node.docId)}
                      onMouseLeave={() => setHoveredId(null)}
                      onPointerDown={(e) => {
                        e.stopPropagation()
                        dragStateRef.current = {
                          mode: "node",
                          docId: node.docId,
                          moved: false,
                        }
                      }}
                      onClick={(e) => {
                        e.stopPropagation()
                        openDoc(node.docId, { openIn: e.altKey ? "peek" : "active" })
                      }}
                    >
                      {/* Sketchy double-ring ink circle */}
                      <circle
                        r={r}
                        fill={fill}
                        stroke={stroke}
                        strokeWidth={hoveredId === node.docId ? 2.8 : 1.9}
                      />
                      <circle
                        r={r + 2.5}
                        fill="none"
                        stroke={stroke}
                        strokeWidth={0.8}
                        strokeDasharray="4 3"
                        strokeOpacity={0.55}
                      />
                      <text
                        textAnchor="middle"
                        dy="0.35em"
                        fontSize={11}
                        fontWeight={700}
                        fill="var(--ll-ink)"
                        style={{ fontFamily: "var(--font-hand)", pointerEvents: "none" }}
                      >
                        {degree}
                      </text>

                      {/* Node Title Label */}
                      <text
                        y={r + 17}
                        textAnchor="middle"
                        fontSize={13}
                        fontWeight={hoveredId === node.docId ? 700 : 600}
                        fill="var(--ll-ink)"
                        stroke="var(--ll-paper)"
                        strokeWidth={4}
                        strokeLinejoin="round"
                        style={{
                          fontFamily: "var(--font-hand)",
                          pointerEvents: "none",
                          paintOrder: "stroke",
                        }}
                      >
                        {node.title.length > 28 ? `${node.title.slice(0, 26)}…` : node.title}
                      </text>
                    </g>
                  )
                })}
              </g>
            </svg>
          )}
        </div>

        {/* Legend */}
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-ink-muted">
          <div className="flex flex-wrap items-center gap-3">
            <span className="inline-flex items-center gap-1.5">
              <span className="size-3 rounded-full border border-ink bg-sticky-yellow" />
              Page Doc
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="size-3 rounded-full border border-ink bg-sticky-blue" />
              Edgeless Whiteboard
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span className="size-3 rounded-full border border-ink bg-sticky-green" />
              Journal
            </span>
            <span className="inline-flex items-center gap-1.5">
              <Badge variant="outline" size="sm">Click node to open • Alt+Click to Peek • Drag nodes or background</Badge>
            </span>
          </div>
          <Button size="xs" variant="ghost" onClick={() => void fetchGraph()}>
            <Icon name="rotate-cw" size={12} />
            <span>Refresh Graph</span>
          </Button>
        </div>
      </Paper>
    </div>
  )
}
