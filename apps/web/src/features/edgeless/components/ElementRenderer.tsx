import * as React from "react"
import type {
  Block,
  DatabaseModel,
  Doc,
  DocMode,
  DocSummary,
  EdgelessElement,
  ElementId,
  FontFamily,
  MindmapNode,
  XYWH,
} from "@/api/types"
import { getBlobUrl } from "@/api/client"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Tape } from "@/components/ui/tape"
import {
  buildEndpointHeadSvg,
  MAGNETIC_ANCHORS,
  routeConnectorEndpoints,
} from "@/features/edgeless/connector-routing"
import { elementBounds, normalizeXYWH } from "@/features/edgeless/geometry"
import {
  buildCleanShapePath,
  buildFreehandRibbons,
  buildScribbledShapeRibbons,
  resolveAdaptiveColor,
} from "@/features/edgeless/ink-render"
import { layoutMindmap } from "@/features/edgeless/mindmap-layout"
import type { DraftBrush, DraftConnector, EdgelessTool } from "@/features/edgeless/types"
import { cn } from "@/lib/utils"

function fontCssVar(family: FontFamily): string {
  switch (family) {
    case "script":
      return "var(--font-script)"
    case "type":
      return "var(--font-type)"
    case "mono":
      return "var(--font-mono)"
    case "sans":
      return "system-ui, -apple-system, sans-serif"
    case "serif":
      return "Georgia, 'Iowan Old Style', serif"
    default:
      return "var(--font-hand)"
  }
}

function deterministicTilt(id: string): number {
  let h = 2166136261
  for (let i = 0; i < id.length; i++) {
    h ^= id.charCodeAt(i)
    h = Math.imul(h, 16777619)
  }
  const unit = ((h >>> 0) % 1000) / 1000
  return (unit * 2 - 1) * 1.65
}

function extractPlainText(blocks: Record<string, Block>, blockId: string): string[] {
  const b = blocks[blockId]
  if (!b) return []
  const lines: string[] = []
  const own = b.content.map((s) => s.text).join("").trim()
  if (own) lines.push(own)
  for (const cid of b.children) {
    const child = blocks[cid]
    if (!child) continue
    const txt = child.content.map((s) => s.text).join("").trim()
    if (txt) lines.push(txt)
  }
  return lines
}

function renderTextWithWikiLinks(
  text: string,
  allDocs: readonly DocSummary[],
  onOpenDoc: (
    docId: string,
    opts?: { mode?: DocMode; openIn?: "active" | "new-tab" | "split" | "peek"; focusElementId?: string },
  ) => void,
): React.ReactNode {
  const parts = text.split(/(\[\[[^\]]+\]\])/g)
  if (parts.length === 1) return text
  return parts.map((part, idx) => {
    const match = /^\[\[([^\]]+)\]\]$/.exec(part)
    if (!match) return <React.Fragment key={idx}>{part}</React.Fragment>
    const targetTitle = match[1].trim()
    const target = allDocs.find(
      (d) => d.title.trim().toLowerCase() === targetTitle.toLowerCase(),
    )
    if (!target) {
      return (
        <span key={idx} className="underline decoration-dotted text-ink-you">
          {targetTitle}
        </span>
      )
    }
    return (
      <span
        key={idx}
        role="button"
        tabIndex={0}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => {
          e.stopPropagation()
          onOpenDoc(target.id, { mode: target.primaryMode })
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault()
            e.stopPropagation()
            onOpenDoc(target.id, { mode: target.primaryMode })
          }
        }}
        className="inline cursor-pointer font-semibold text-[var(--ll-ink-you)] underline decoration-dotted decoration-[var(--ll-ink-you)]/80 underline-offset-2 hover:text-ink"
      >
        {target.title}
      </span>
    )
  })
}

export interface WorldElementsProps {
  workspaceId: string
  doc: Doc
  elements: readonly EdgelessElement[]
  elementsById: Readonly<Record<string, EdgelessElement>>
  databases: Record<string, DatabaseModel>
  allDocs: readonly DocSummary[]
  darkMode: boolean
  activeTool: EdgelessTool
  selectedIds: ReadonlySet<string>
  hoveredId: ElementId | null
  editingElementId: ElementId | null
  selectedMindmapNode: { elementId: ElementId; nodeId: string } | null
  editingMindmapNode: { elementId: ElementId; nodeId: string } | null
  reparentDrag: {
    elementId: ElementId
    sourceNodeId: string
    hoverTargetNodeId: string | null
  } | null
  draftConnector: DraftConnector | null
  draftBrush: DraftBrush | null
  readOnly?: boolean
  onHoverElement: (id: ElementId | null) => void
  onElementPointerDown: (el: EdgelessElement, e: React.PointerEvent) => void
  onElementDoubleClick: (el: EdgelessElement, e: React.MouseEvent) => void
  onStartConnectorFromPort: (
    elementId: ElementId,
    anchor: [number, number],
    e: React.PointerEvent,
  ) => void
  onCommitInlineText: (elementId: ElementId, nextText: string) => void
  onCancelInlineEdit: () => void
  onToggleNoteCollapse: (elementId: ElementId) => void
  onToggleNoteShowInPage: (elementId: ElementId) => void
  onInsertFramePortal: (frameId: ElementId) => void
  onExportFrameSvg: (frameId: ElementId) => void
  onSelectMindmapNode: (elementId: ElementId, nodeId: string) => void
  onStartEditMindmapNode: (elementId: ElementId, nodeId: string) => void
  onCommitMindmapNodeText: (elementId: ElementId, nodeId: string, text: string) => void
  onToggleMindmapCollapse: (elementId: ElementId, nodeId: string) => void
  onStartMindmapNodeDrag: (
    elementId: ElementId,
    nodeId: string,
    e: React.PointerEvent,
  ) => void
  onHoverMindmapDropTarget: (nodeId: string | null) => void
  onOpenDoc: (
    docId: string,
    opts?: { mode?: DocMode; openIn?: "active" | "new-tab" | "split" | "peek"; focusElementId?: string },
  ) => void
  renderNoteEditor?: (noteBlockId: string) => React.ReactNode
  renderDatabase?: (databaseId: string) => React.ReactNode
}

export function WorldElements({
  workspaceId,
  doc,
  elements,
  elementsById,
  databases,
  allDocs,
  darkMode,
  activeTool,
  selectedIds,
  hoveredId,
  editingElementId,
  selectedMindmapNode,
  editingMindmapNode,
  reparentDrag,
  draftConnector,
  draftBrush,
  readOnly = false,
  onHoverElement,
  onElementPointerDown,
  onElementDoubleClick,
  onStartConnectorFromPort,
  onCommitInlineText,
  onCancelInlineEdit,
  onToggleNoteCollapse,
  onToggleNoteShowInPage,
  onInsertFramePortal,
  onExportFrameSvg,
  onSelectMindmapNode,
  onStartEditMindmapNode,
  onCommitMindmapNodeText,
  onToggleMindmapCollapse,
  onStartMindmapNodeDrag,
  onHoverMindmapDropTarget,
  onOpenDoc,
  renderNoteEditor,
  renderDatabase,
}: WorldElementsProps) {
  const sorted = React.useMemo(
    () =>
      [...elements].sort((a, b) => {
        // Frames always sit beneath regular elements unless explicitly higher zIndex
        const aFrame = a.kind.type === "frame" ? 0 : 1
        const bFrame = b.kind.type === "frame" ? 0 : 1
        if (aFrame !== bFrame) return aFrame - bFrame
        if (a.zIndex !== b.zIndex) return a.zIndex - b.zIndex
        return a.id.localeCompare(b.id)
      }),
    [elements],
  )

  const frameOrderMap = React.useMemo(() => {
    const frames = elements
      .filter((e) => e.kind.type === "frame")
      .sort((a, b) => {
        const oa = a.kind.type === "frame" ? a.kind.order : 0
        const ob = b.kind.type === "frame" ? b.kind.order : 0
        return oa !== ob ? oa - ob : a.xywh.y - b.xywh.y || a.xywh.x - b.xywh.x
      })
    return new Map(frames.map((f, idx) => [f.id, idx + 1]))
  }, [elements])

  const showPorts = !readOnly && (activeTool === "connector" || draftConnector !== null)

  return (
    <>
      {sorted.map((el) => {
        const isSelected = selectedIds.has(el.id)
        const isHovered = hoveredId === el.id
        const isEditing = editingElementId === el.id
        const box = normalizeXYWH(el.xywh)

        if (el.kind.type === "connector") {
          return (
            <ConnectorItem
              key={el.id}
              el={el}
              elementsById={elementsById}
              darkMode={darkMode}
              isSelected={isSelected}
              isEditing={isEditing}
              readOnly={readOnly}
              onPointerDown={(e) => onElementPointerDown(el, e)}
              onDoubleClick={(e) => onElementDoubleClick(el, e)}
              onCommitLabel={(txt) => onCommitInlineText(el.id, txt)}
              onCancelEdit={onCancelInlineEdit}
            />
          )
        }

        if (el.kind.type === "brush" || el.kind.type === "highlighter") {
          return (
            <FreehandItem
              key={el.id}
              el={el}
              darkMode={darkMode}
              isSelected={isSelected}
              readOnly={readOnly}
              onPointerDown={(e) => onElementPointerDown(el, e)}
            />
          )
        }

        if (el.kind.type === "mindmap") {
          return (
            <MindmapItem
              key={el.id}
              el={el}
              darkMode={darkMode}
              isSelected={isSelected}
              selectedNodeId={
                selectedMindmapNode?.elementId === el.id ? selectedMindmapNode.nodeId : null
              }
              editingNodeId={
                editingMindmapNode?.elementId === el.id ? editingMindmapNode.nodeId : null
              }
              reparentDrag={reparentDrag?.elementId === el.id ? reparentDrag : null}
              readOnly={readOnly}
              onPointerDown={(e) => onElementPointerDown(el, e)}
              onSelectNode={(nid) => onSelectMindmapNode(el.id, nid)}
              onStartEditNode={(nid) => onStartEditMindmapNode(el.id, nid)}
              onCommitNodeText={(nid, txt) => onCommitMindmapNodeText(el.id, nid, txt)}
              onCancelEdit={onCancelInlineEdit}
              onToggleCollapse={(nid) => onToggleMindmapCollapse(el.id, nid)}
              onStartNodeDrag={(nid, e) => onStartMindmapNodeDrag(el.id, nid, e)}
              onHoverDropTarget={onHoverMindmapDropTarget}
            />
          )
        }

        const canConnect =
          el.kind.type !== "frame" && el.kind.type !== "group"

        return (
          <div
            key={el.id}
            data-testid={`edgeless-el-${el.kind.type}`}
            data-element-id={el.id}
            onPointerEnter={() => !readOnly && onHoverElement(el.id)}
            onPointerLeave={() => !readOnly && hoveredId === el.id && onHoverElement(null)}
            onPointerDown={(e) => {
              if (readOnly) return
              onElementPointerDown(el, e)
            }}
            onDoubleClick={(e) => {
              if (readOnly) return
              onElementDoubleClick(el, e)
            }}
            className={cn(
              "absolute select-none",
              readOnly ? "pointer-events-none" : "pointer-events-auto",
            )}
            style={{
              left: box.x,
              top: box.y,
              width: box.w,
              height: box.h,
              opacity: el.opacity,
              transform: Math.abs(el.rotate) > 0.05 ? `rotate(${el.rotate}deg)` : undefined,
              transformOrigin: "center center",
              zIndex: el.kind.type === "frame" ? 1 : el.kind.type === "group" ? 2 : 10,
            }}
          >
            {el.kind.type === "frame" && (
              <FrameContent
                el={el}
                slideNumber={frameOrderMap.get(el.id) ?? 1}
                darkMode={darkMode}
                isSelected={isSelected}
                isEditing={isEditing}
                readOnly={readOnly}
                onCommitTitle={(txt) => onCommitInlineText(el.id, txt)}
                onCancelEdit={onCancelInlineEdit}
                onInsertPortal={() => onInsertFramePortal(el.id)}
                onExportSvg={() => onExportFrameSvg(el.id)}
              />
            )}

            {el.kind.type === "group" && (
              <div
                className={cn(
                  "pointer-events-none size-full rounded-md border-[1.5px] border-dashed transition-colors",
                  isSelected || isHovered
                    ? "border-ink-you/70 bg-ink-you/5"
                    : "border-pencil-mark/30",
                )}
              >
                {(isSelected || isHovered) && (
                  <span className="absolute -top-6 left-1 rounded bg-slip px-1.5 py-0.5 font-hand text-xs font-bold text-ink-soft shadow-xs">
                    {el.kind.title}
                  </span>
                )}
              </div>
            )}

            {el.kind.type === "noteCard" && (
              <NoteCardContent
                el={el}
                doc={doc}
                allDocs={allDocs}
                readOnly={readOnly}
                onToggleCollapse={() => onToggleNoteCollapse(el.id)}
                onToggleShowInPage={() => onToggleNoteShowInPage(el.id)}
                onOpenDoc={onOpenDoc}
                renderNoteEditor={renderNoteEditor}
              />
            )}

            {el.kind.type === "stickyNote" && (
              <StickyNoteContent
                el={el}
                allDocs={allDocs}
                isEditing={isEditing}
                onCommitText={(txt) => onCommitInlineText(el.id, txt)}
                onCancelEdit={onCancelInlineEdit}
                onOpenDoc={onOpenDoc}
              />
            )}

            {el.kind.type === "edgelessText" && (
              <EdgelessTextContent
                el={el}
                darkMode={darkMode}
                isEditing={isEditing}
                onCommitText={(txt) => onCommitInlineText(el.id, txt)}
                onCancelEdit={onCancelInlineEdit}
              />
            )}

            {el.kind.type === "shape" && (
              <ShapeContent
                el={el}
                box={box}
                darkMode={darkMode}
                isEditing={isEditing}
                onCommitText={(txt) => onCommitInlineText(el.id, txt)}
                onCancelEdit={onCancelInlineEdit}
              />
            )}

            {el.kind.type === "mediaEmbed" && (
              <MediaEmbedContent
                workspaceId={workspaceId}
                block={doc.blocks[el.kind.blockId]}
                databases={databases}
                allDocs={allDocs}
                readOnly={readOnly}
                onOpenDoc={onOpenDoc}
                renderDatabase={renderDatabase}
              />
            )}

            {/* Magnetic Connector Anchor Ports (N / E / S / W) */}
            {showPorts && canConnect && (isHovered || isSelected || draftConnector?.hoverTargetId === el.id) && (
              <>
                {MAGNETIC_ANCHORS.map((port) => {
                  const isSnapTarget =
                    draftConnector?.hoverTargetId === el.id &&
                    draftConnector.hoverTargetAnchor?.[0] === port.anchor[0] &&
                    draftConnector.hoverTargetAnchor?.[1] === port.anchor[1]
                  return (
                    <button
                      key={port.id}
                      type="button"
                      data-testid={`anchor-port-${el.id}-${port.id}`}
                      aria-label={`Connect from ${port.id} anchor`}
                      onPointerDown={(e) => {
                        e.stopPropagation()
                        onStartConnectorFromPort(el.id, port.anchor, e)
                      }}
                      className={cn(
                        "pointer-events-auto absolute z-30 size-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 transition-transform hover:scale-125",
                        isSnapTarget && "scale-150 ring-4 ring-marker/35",
                      )}
                      style={{
                        left: `${port.anchor[0] * 100}%`,
                        top: `${port.anchor[1] * 100}%`,
                        backgroundColor: isSnapTarget ? "var(--ll-marker)" : "var(--ll-paper)",
                        borderColor: isSnapTarget ? "var(--ll-marker)" : "var(--ll-ink-you)",
                        boxShadow: "0 0 8px color-mix(in srgb, var(--ll-ink-you) 45%, transparent)",
                      }}
                    />
                  )
                })}
              </>
            )}
          </div>
        )
      })}

      {/* Live Draft Connector Preview */}
      {draftConnector && (
        <DraftConnectorPreview
          draft={draftConnector}
          elementsById={elementsById}
        />
      )}

      {/* Live Draft Freehand Brush / Highlighter Preview */}
      {draftBrush && draftBrush.points.length > 0 && (
        <DraftBrushPreview draft={draftBrush} darkMode={darkMode} />
      )}
    </>
  )
}

// -----------------------------------------------------------------------------
// Frame Artboard
// -----------------------------------------------------------------------------

function FrameContent({
  el,
  slideNumber,
  darkMode,
  isSelected,
  isEditing,
  readOnly,
  onCommitTitle,
  onCancelEdit,
  onInsertPortal,
  onExportSvg,
}: {
  el: EdgelessElement
  slideNumber: number
  darkMode: boolean
  isSelected: boolean
  isEditing: boolean
  readOnly: boolean
  onCommitTitle: (t: string) => void
  onCancelEdit: () => void
  onInsertPortal: () => void
  onExportSvg: () => void
}) {
  if (el.kind.type !== "frame") return null
  const [draft, setDraft] = React.useState(el.kind.title)
  React.useEffect(() => {
    if (el.kind.type === "frame") setDraft(el.kind.title)
  }, [el.kind])

  const bg = el.kind.background
    ? resolveAdaptiveColor(el.kind.background, darkMode)
    : "color-mix(in srgb, var(--ll-paper) 72%, transparent)"

  return (
    <div
      className="relative size-full rounded-md border-2 border-dashed transition-colors"
      style={{
        backgroundColor: bg,
        borderColor: isSelected ? "var(--ll-ink-you)" : "var(--ll-pencil-mark)",
        boxShadow: "var(--ll-shadow-loose)",
      }}
    >
      {/* Frame Title Header Pill */}
      {!readOnly && (
        <div
          className="absolute -top-9 left-0 flex items-center gap-1.5 rounded-t-md border border-b-0 border-pencil-mark/60 bg-slip px-2.5 py-1 shadow-xs"
          onPointerDown={(e) => {
            if (isEditing) e.stopPropagation()
          }}
        >
          <span className="rounded bg-marker/20 px-1.5 py-0.5 font-mono text-[10px] font-bold text-ink">
            #{slideNumber}
          </span>
          {isEditing ? (
            <input
              autoFocus
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onBlur={() => onCommitTitle(draft.trim() || "Untitled Frame")}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault()
                  onCommitTitle(draft.trim() || "Untitled Frame")
                } else if (e.key === "Escape") {
                  e.preventDefault()
                  onCancelEdit()
                }
              }}
              className="w-44 bg-transparent font-hand text-xs font-bold text-ink focus:outline-none"
            />
          ) : (
            <span className="max-w-56 truncate font-hand text-xs font-bold text-ink">
              {el.kind.title}
            </span>
          )}

          <button
            type="button"
            title="Insert as Page Mode Portal"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              e.stopPropagation()
              onInsertPortal()
            }}
            className="ml-1 flex items-center gap-1 rounded px-1.5 py-0.5 font-hand text-[11px] text-ink-you transition-colors hover:bg-paper-shade"
          >
            <Icon name="external-link" size={11} />
            <span>Portal</span>
          </button>

          <button
            type="button"
            title="Export Frame as SVG"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              e.stopPropagation()
              onExportSvg()
            }}
            className="flex size-5 items-center justify-center rounded text-ink-soft transition-colors hover:bg-paper-shade hover:text-ink"
          >
            <Icon name="download" size={11} />
          </button>
        </div>
      )}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Looseleaf Note Card
// -----------------------------------------------------------------------------

function NoteCardContent({
  el,
  doc,
  allDocs,
  readOnly,
  onToggleCollapse,
  onToggleShowInPage,
  onOpenDoc,
  renderNoteEditor,
}: {
  el: EdgelessElement
  doc: Doc
  allDocs: readonly DocSummary[]
  readOnly: boolean
  onToggleCollapse: () => void
  onToggleShowInPage: () => void
  onOpenDoc: WorldElementsProps["onOpenDoc"]
  renderNoteEditor?: (noteBlockId: string) => React.ReactNode
}) {
  if (el.kind.type !== "noteCard") return null
  const block = doc.blocks[el.kind.blockId]
  const title =
    block && block.kind.type === "noteContainer" && block.kind.title
      ? block.kind.title
      : "Note Card"
  const fallbackLines = extractPlainText(doc.blocks, el.kind.blockId)

  return (
    <Paper
      stock={el.kind.stock}
      tilt={false}
      shadow="paper"
      tape="top"
      className="flex size-full flex-col overflow-hidden rounded-xs border border-pencil-mark/40"
    >
      {/* Drag Header Strip */}
      <div className="flex shrink-0 items-center justify-between gap-2 border-b border-pencil-mark/30 bg-paper-shade/40 px-3 py-1.5">
        <div className="flex min-w-0 items-center gap-1.5">
          <Icon name="file-text" size={13} className="shrink-0 text-ink-you" />
          <span className="truncate font-hand text-xs font-bold text-ink">{title}</span>
        </div>
        {!readOnly && (
          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              title={el.kind.showInPage ? "Visible in Page Mode" : "Hidden in Page Mode"}
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation()
                onToggleShowInPage()
              }}
              className={cn(
                "flex h-5 items-center gap-1 rounded px-1.5 font-hand text-[10px] transition-colors",
                el.kind.showInPage
                  ? "bg-accent text-ink"
                  : "text-ink-muted hover:bg-paper-shade",
              )}
            >
              <Icon name={el.kind.showInPage ? "eye" : "eye-off"} size={11} />
              <span>Page</span>
            </button>
            <button
              type="button"
              title={el.kind.collapsed ? "Expand note card" : "Collapse note card"}
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation()
                onToggleCollapse()
              }}
              className="flex size-5 items-center justify-center rounded text-ink-soft hover:bg-paper-shade"
            >
              <Icon name={el.kind.collapsed ? "chevron-right" : "chevron-down"} size={12} />
            </button>
          </div>
        )}
      </div>

      {/* Embedded Page Editor or Fallback Preview */}
      {!el.kind.collapsed && (
        <div
          className="min-h-0 flex-1 overflow-auto p-2 text-[13px] leading-snug text-ink select-text"
          onPointerDown={(e) => {
            if (!readOnly) e.stopPropagation()
          }}
        >
          {renderNoteEditor ? (
            renderNoteEditor(el.kind.blockId)
          ) : fallbackLines.length > 0 ? (
            <div className="grid gap-1 font-hand text-[13px] leading-snug">
              {fallbackLines.map((line, i) => (
                <p key={i} className={i === 0 ? "font-bold text-ink" : "text-ink-soft"}>
                  {renderTextWithWikiLinks(line, allDocs, onOpenDoc)}
                </p>
              ))}
            </div>
          ) : (
            <p className="font-hand text-xs italic text-ink-muted">
              Empty note card — click to write blocks.
            </p>
          )}
        </div>
      )}
    </Paper>
  )
}

// -----------------------------------------------------------------------------
// Looseleaf Sticky Note
// -----------------------------------------------------------------------------

function StickyNoteContent({
  el,
  allDocs,
  isEditing,
  onCommitText,
  onCancelEdit,
  onOpenDoc,
}: {
  el: EdgelessElement
  allDocs: readonly DocSummary[]
  isEditing: boolean
  onCommitText: (txt: string) => void
  onCancelEdit: () => void
  onOpenDoc: WorldElementsProps["onOpenDoc"]
}) {
  if (el.kind.type !== "stickyNote") return null
  const [draft, setDraft] = React.useState(el.kind.text)
  React.useEffect(() => {
    if (el.kind.type === "stickyNote") setDraft(el.kind.text)
  }, [el.kind])

  const tiltDeg = el.kind.tilted ? deterministicTilt(el.id) : 0

  return (
    <div
      className="relative flex size-full flex-col px-3.5 pt-5 pb-2.5 font-script text-[15px] leading-snug text-ink"
      style={{
        backgroundColor: `var(--ll-sticky-${el.kind.color})`,
        backgroundImage: "var(--ll-sticky-sheen)",
        boxShadow: "var(--ll-shadow-sticky)",
        transform: tiltDeg ? `rotate(${tiltDeg}deg)` : undefined,
        borderRadius: "2px",
      }}
    >
      {/* Masking tape strip */}
      <Tape
        kind="masking"
        length={58}
        height={18}
        angle={tiltDeg * -1.4}
        seed={`sticky-tape:${el.id}`}
        className="pointer-events-none absolute -top-2.5 left-1/2 -ml-7"
      />
      {isEditing ? (
        <textarea
          autoFocus
          data-testid="inline-sticky-textarea"
          value={draft}
          onPointerDown={(e) => e.stopPropagation()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => onCommitText(draft)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault()
              onCancelEdit()
            } else if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
              e.preventDefault()
              onCommitText(draft)
            }
          }}
          className="size-full resize-none bg-transparent font-script text-[15px] leading-snug text-ink focus:outline-none"
        />
      ) : (
        <div className="size-full overflow-hidden whitespace-pre-wrap break-words">
          {el.kind.text ? (
            renderTextWithWikiLinks(el.kind.text, allDocs, onOpenDoc)
          ) : (
            <span className="italic opacity-55">Double-click to write...</span>
          )}
        </div>
      )}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Edgeless Free Text
// -----------------------------------------------------------------------------

function EdgelessTextContent({
  el,
  darkMode,
  isEditing,
  onCommitText,
  onCancelEdit,
}: {
  el: EdgelessElement
  darkMode: boolean
  isEditing: boolean
  onCommitText: (txt: string) => void
  onCancelEdit: () => void
}) {
  if (el.kind.type !== "edgelessText") return null
  const textValue = el.kind.spans.map((s) => s.text).join("")
  const [draft, setDraft] = React.useState(textValue)
  React.useEffect(() => {
    setDraft(textValue)
  }, [textValue])

  const color = resolveAdaptiveColor(el.kind.color, darkMode)
  const commonStyle: React.CSSProperties = {
    fontFamily: fontCssVar(el.kind.fontFamily),
    fontSize: `${el.kind.fontSize}px`,
    color,
    textAlign: el.kind.align,
    lineHeight: 1.32,
  }

  if (isEditing) {
    return (
      <textarea
        autoFocus
        data-testid="inline-text-textarea"
        value={draft}
        onPointerDown={(e) => e.stopPropagation()}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => onCommitText(draft)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault()
            onCancelEdit()
          } else if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
            e.preventDefault()
            onCommitText(draft)
          }
        }}
        style={commonStyle}
        className="size-full resize-none rounded border border-ink-you/60 bg-paper/70 px-1.5 py-1 focus:outline-none"
      />
    )
  }

  return (
    <div
      style={commonStyle}
      className="size-full whitespace-pre-wrap break-words px-1 py-0.5"
    >
      {textValue || <span className="italic opacity-50">Double-click to type</span>}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Scribbled / General Shape
// -----------------------------------------------------------------------------

function ShapeContent({
  el,
  box,
  darkMode,
  isEditing,
  onCommitText,
  onCancelEdit,
}: {
  el: EdgelessElement
  box: XYWH
  darkMode: boolean
  isEditing: boolean
  onCommitText: (txt: string) => void
  onCancelEdit: () => void
}) {
  if (el.kind.type !== "shape") return null
  const { shapeType, style, fill, stroke, strokeWidth, dashed, text, fontSize, radius } = el.kind
  const [draft, setDraft] = React.useState(text)
  React.useEffect(() => {
    setDraft(text)
  }, [text])

  const resolvedFill = fill ? resolveAdaptiveColor(fill, darkMode) : "none"
  const resolvedStroke = resolveAdaptiveColor(stroke, darkMode)

  const cleanPath = React.useMemo(
    () => buildCleanShapePath(shapeType, box.w, box.h, radius),
    [shapeType, box.w, box.h, radius],
  )

  const scribbled = React.useMemo(() => {
    if (style !== "scribbled" || dashed) return null
    return buildScribbledShapeRibbons(el.id, shapeType, box.w, box.h, radius, strokeWidth)
  }, [el.id, style, dashed, shapeType, box.w, box.h, radius, strokeWidth])

  return (
    <div className="relative size-full">
      <svg
        width={box.w}
        height={box.h}
        viewBox={`0 0 ${box.w} ${box.h}`}
        className="pointer-events-none block overflow-visible"
      >
        {/* Fill surface */}
        {resolvedFill !== "none" && (
          <path d={cleanPath} fill={resolvedFill} stroke="none" />
        )}

        {/* Outline: Scribbled Looseleaf Felt-Tip OR General Crisp Vector */}
        {scribbled ? (
          <g>
            {scribbled.layers.map((layer, idx) => (
              <path
                key={idx}
                d={layer.d}
                fill={resolvedStroke}
                fillOpacity={layer.opacity}
                fillRule={layer.rule}
              />
            ))}
          </g>
        ) : (
          <path
            d={cleanPath}
            fill="none"
            stroke={resolvedStroke}
            strokeWidth={strokeWidth}
            strokeDasharray={dashed ? "8 6" : undefined}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}
      </svg>

      {/* Centered Label Text */}
      <div
        className={cn(
          "pointer-events-none absolute inset-0 flex items-center justify-center text-center",
          shapeType === "diamond" ? "px-10 py-4" : "p-3",
        )}
      >
        {isEditing ? (
          <textarea
            autoFocus
            data-testid="inline-shape-textarea"
            value={draft}
            onPointerDown={(e) => e.stopPropagation()}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => onCommitText(draft)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault()
                onCancelEdit()
              } else if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
                e.preventDefault()
                onCommitText(draft)
              }
            }}
            style={{ fontSize: `${fontSize}px`, color: resolvedStroke }}
            className="pointer-events-auto max-h-full w-full resize-none rounded bg-paper/80 p-1 text-center font-hand font-semibold leading-tight focus:outline-none"
          />
        ) : (
          <span
            style={{ fontSize: `${fontSize}px`, color: resolvedStroke }}
            className="max-h-full overflow-hidden font-hand font-semibold leading-tight whitespace-pre-wrap break-words"
          >
            {text}
          </span>
        )}
      </div>
    </div>
  )
}

// -----------------------------------------------------------------------------
// Smart Connector (Live Routed SVG + Label)
// -----------------------------------------------------------------------------

function ConnectorItem({
  el,
  elementsById,
  darkMode,
  isSelected,
  isEditing,
  readOnly,
  onPointerDown,
  onDoubleClick,
  onCommitLabel,
  onCancelEdit,
}: {
  el: EdgelessElement
  elementsById: Readonly<Record<string, EdgelessElement>>
  darkMode: boolean
  isSelected: boolean
  isEditing: boolean
  readOnly: boolean
  onPointerDown: (e: React.PointerEvent) => void
  onDoubleClick: (e: React.MouseEvent) => void
  onCommitLabel: (txt: string) => void
  onCancelEdit: () => void
}) {
  if (el.kind.type !== "connector") return null
  const [draft, setDraft] = React.useState(el.kind.label ?? "")
  React.useEffect(() => {
    if (el.kind.type === "connector") setDraft(el.kind.label ?? "")
  }, [el.kind])

  const routed = React.useMemo(
    () =>
      routeConnectorEndpoints(
        el.kind.type === "connector" ? el.kind.mode : "straight",
        el.kind.type === "connector" ? el.kind.source : { kind: "point", x: 0, y: 0 },
        el.kind.type === "connector" ? el.kind.target : { kind: "point", x: 0, y: 0 },
        elementsById,
        el.id,
      ),
    [el.id, el.kind, elementsById],
  )

  const strokeColor = resolveAdaptiveColor(el.kind.stroke, darkMode)
  const frontHead = buildEndpointHeadSvg(
    el.kind.frontStyle,
    routed.start,
    routed.startAngle + Math.PI,
    el.kind.strokeWidth,
  )
  const rearHead = buildEndpointHeadSvg(
    el.kind.rearStyle,
    routed.end,
    routed.endAngle,
    el.kind.strokeWidth,
  )

  return (
    <div
      data-testid="edgeless-el-connector"
      data-element-id={el.id}
      className="pointer-events-none absolute top-0 left-0 z-15"
      style={{ opacity: el.opacity }}
    >
      <svg className="pointer-events-none overflow-visible" width={1} height={1}>
        {/* Wide transparent hit target */}
        {!readOnly && (
          <path
            d={routed.svgPath}
            fill="none"
            stroke="transparent"
            strokeWidth={Math.max(16, el.kind.strokeWidth + 12)}
            className="pointer-events-stroke cursor-pointer"
            onPointerDown={onPointerDown}
            onDoubleClick={onDoubleClick}
          />
        )}

        {/* Selection highlight glow */}
        {isSelected && (
          <path
            d={routed.svgPath}
            fill="none"
            stroke="var(--ll-ink-you)"
            strokeOpacity={0.3}
            strokeWidth={el.kind.strokeWidth + 6}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}

        {/* Connector line */}
        <path
          d={routed.svgPath}
          fill="none"
          stroke={strokeColor}
          strokeWidth={el.kind.strokeWidth}
          strokeDasharray={el.kind.dashed ? "8 6" : undefined}
          strokeLinecap="round"
          strokeLinejoin="round"
        />

        {/* Source arrowhead */}
        {frontHead && (
          <path
            d={frontHead.path}
            fill={frontHead.filled ? strokeColor : "none"}
            stroke={strokeColor}
            strokeWidth={el.kind.strokeWidth}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}

        {/* Target arrowhead */}
        {rearHead && (
          <path
            d={rearHead.path}
            fill={rearHead.filled ? strokeColor : "none"}
            stroke={strokeColor}
            strokeWidth={el.kind.strokeWidth}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}
      </svg>

      {/* Midpoint Label Pill */}
      {(el.kind.label || isEditing) && (
        <div
          className={cn(
            "absolute -translate-x-1/2 -translate-y-1/2 rounded border border-pencil-mark/60 bg-slip px-2 py-0.5 font-hand text-xs font-semibold text-ink shadow-xs whitespace-nowrap",
            readOnly ? "pointer-events-none" : "pointer-events-auto cursor-pointer",
          )}
          style={{ left: routed.labelPosition[0], top: routed.labelPosition[1] }}
          onPointerDown={(e) => {
            if (isEditing) e.stopPropagation()
            else onPointerDown(e)
          }}
          onDoubleClick={onDoubleClick}
        >
          {isEditing ? (
            <input
              autoFocus
              value={draft}
              placeholder="Connector label..."
              onChange={(e) => setDraft(e.target.value)}
              onBlur={() => onCommitLabel(draft.trim())}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault()
                  onCommitLabel(draft.trim())
                } else if (e.key === "Escape") {
                  e.preventDefault()
                  onCancelEdit()
                }
              }}
              className="w-32 bg-transparent text-center font-hand text-xs font-semibold text-ink focus:outline-none"
            />
          ) : (
            el.kind.label
          )}
        </div>
      )}
    </div>
  )
}

function DraftConnectorPreview({
  draft,
  elementsById,
}: {
  draft: DraftConnector
  elementsById: Readonly<Record<string, EdgelessElement>>
}) {
  const source: { kind: "element"; elementId: string; anchor: [number, number] } | { kind: "point"; x: number; y: number } =
    draft.sourceElementId
      ? { kind: "element", elementId: draft.sourceElementId, anchor: draft.sourceAnchor }
      : { kind: "point", x: draft.sourcePoint[0], y: draft.sourcePoint[1] }

  const target: { kind: "element"; elementId: string; anchor: [number, number] } | { kind: "point"; x: number; y: number } =
    draft.hoverTargetId && draft.hoverTargetAnchor
      ? { kind: "element", elementId: draft.hoverTargetId, anchor: draft.hoverTargetAnchor }
      : { kind: "point", x: draft.currentPoint[0], y: draft.currentPoint[1] }

  const routed = routeConnectorEndpoints("curve", source, target, elementsById)
  const head = buildEndpointHeadSvg("arrow", routed.end, routed.endAngle, 2.2)

  return (
    <svg className="pointer-events-none absolute top-0 left-0 z-30 overflow-visible" width={1} height={1}>
      <path
        d={routed.svgPath}
        fill="none"
        stroke="var(--ll-ink-you)"
        strokeWidth={2.2}
        strokeDasharray="6 4"
        strokeLinecap="round"
      />
      {head && (
        <path
          d={head.path}
          fill="none"
          stroke="var(--ll-ink-you)"
          strokeWidth={2.2}
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      )}
    </svg>
  )
}

// -----------------------------------------------------------------------------
// Freehand Brush & Highlighter Strokes
// -----------------------------------------------------------------------------

function FreehandItem({
  el,
  darkMode,
  isSelected,
  readOnly,
  onPointerDown,
}: {
  el: EdgelessElement
  darkMode: boolean
  isSelected: boolean
  readOnly: boolean
  onPointerDown: (e: React.PointerEvent) => void
}) {
  if (el.kind.type !== "brush" && el.kind.type !== "highlighter") return null
  const isHighlighter = el.kind.type === "highlighter"
  const penKind = el.kind.type === "brush" ? el.kind.penKind : "highlighter"
  const color = isHighlighter
    ? el.kind.color
    : resolveAdaptiveColor(el.kind.color, darkMode)

  const ribbons = React.useMemo(
    () =>
      buildFreehandRibbons(
        el.id,
        el.kind.type === "brush" || el.kind.type === "highlighter" ? el.kind.points : [],
        penKind,
        el.kind.type === "brush" || el.kind.type === "highlighter" ? el.kind.strokeWidth : 2,
        false,
      ),
    [el.id, el.kind, penKind],
  )

  const b = elementBounds(el)

  return (
    <div
      data-testid={isHighlighter ? "edgeless-el-highlighter" : "edgeless-el-brush"}
      data-element-id={el.id}
      className="pointer-events-none absolute top-0 left-0 z-12"
      style={{
        opacity: el.opacity,
        mixBlendMode: isHighlighter ? (darkMode ? "screen" : "multiply") : undefined,
      }}
    >
      <svg className="pointer-events-none overflow-visible" width={1} height={1}>
        {ribbons.layers.map((layer, idx) => (
          <path
            key={idx}
            d={layer.d}
            fill={color}
            fillOpacity={isHighlighter ? Math.min(0.45, layer.opacity) : layer.opacity}
            fillRule={layer.rule}
            className={readOnly ? "pointer-events-none" : "pointer-events-auto cursor-pointer"}
            onPointerDown={onPointerDown}
          />
        ))}
        {isSelected && (
          <rect
            x={b.x}
            y={b.y}
            width={b.w}
            height={b.h}
            fill="none"
            stroke="var(--ll-ink-you)"
            strokeWidth={1}
            strokeDasharray="4 4"
          />
        )}
      </svg>
    </div>
  )
}

function DraftBrushPreview({
  draft,
  darkMode,
}: {
  draft: DraftBrush
  darkMode: boolean
}) {
  const isHighlighter = draft.kind === "highlighter"
  const color = isHighlighter ? draft.color : resolveAdaptiveColor(draft.color, darkMode)
  const ribbons = buildFreehandRibbons(
    "draft",
    draft.points,
    isHighlighter ? "highlighter" : draft.penKind,
    draft.strokeWidth,
    true,
  )

  const isSimplePolyline = draft.points.length > 80

  return (
    <svg
      className="pointer-events-none absolute top-0 left-0 z-30 overflow-visible"
      width={1}
      height={1}
      style={{ mixBlendMode: isHighlighter ? (darkMode ? "screen" : "multiply") : undefined }}
    >
      {ribbons.layers.map((layer, idx) =>
        isSimplePolyline ? (
          <path
            key={idx}
            d={layer.d}
            fill="none"
            stroke={color}
            strokeOpacity={layer.opacity}
            strokeWidth={draft.strokeWidth}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        ) : (
          <path
            key={idx}
            d={layer.d}
            fill={color}
            fillOpacity={isHighlighter ? Math.min(0.45, layer.opacity) : layer.opacity}
            fillRule={layer.rule}
          />
        ),
      )}
    </svg>
  )
}

// -----------------------------------------------------------------------------
// Interactive Mindmap Tree
// -----------------------------------------------------------------------------

function MindmapItem({
  el,
  darkMode,
  isSelected,
  selectedNodeId,
  editingNodeId,
  reparentDrag,
  readOnly,
  onPointerDown,
  onSelectNode,
  onStartEditNode,
  onCommitNodeText,
  onCancelEdit,
  onToggleCollapse,
  onStartNodeDrag,
  onHoverDropTarget,
}: {
  el: EdgelessElement
  darkMode: boolean
  isSelected: boolean
  selectedNodeId: string | null
  editingNodeId: string | null
  reparentDrag: { elementId: string; sourceNodeId: string; hoverTargetNodeId: string | null } | null
  readOnly: boolean
  onPointerDown: (e: React.PointerEvent) => void
  onSelectNode: (nodeId: string) => void
  onStartEditNode: (nodeId: string) => void
  onCommitNodeText: (nodeId: string, text: string) => void
  onCancelEdit: () => void
  onToggleCollapse: (nodeId: string) => void
  onStartNodeDrag: (nodeId: string, e: React.PointerEvent) => void
  onHoverDropTarget: (nodeId: string | null) => void
}) {
  if (el.kind.type !== "mindmap") return null
  const { layout, style, root } = el.kind
  const laid = React.useMemo(
    () => layoutMindmap(root, [el.xywh.x, el.xywh.y], layout, style),
    [root, el.xywh.x, el.xywh.y, layout, style],
  )

  return (
    <div
      data-testid="edgeless-el-mindmap"
      data-element-id={el.id}
      className="pointer-events-none absolute top-0 left-0 z-14"
      style={{ opacity: el.opacity }}
    >
      {/* Branch curves SVG */}
      <svg className="pointer-events-none overflow-visible" width={1} height={1}>
        {laid.branches.map((br) => (
          <path
            key={`${br.fromId}-${br.toId}`}
            d={br.svgPath}
            fill="none"
            stroke={resolveAdaptiveColor(br.color, darkMode)}
            strokeWidth={2.2}
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        ))}
      </svg>

      {/* Node pills */}
      {laid.nodes.map((node) => {
        const isNodeSelected = isSelected && selectedNodeId === node.id
        const isNodeEditing = editingNodeId === node.id
        const isDropTarget =
          reparentDrag !== null &&
          reparentDrag.sourceNodeId !== node.id &&
          reparentDrag.hoverTargetNodeId === node.id
        const isDraggingSelf = reparentDrag?.sourceNodeId === node.id
        const accent = resolveAdaptiveColor(node.color, darkMode)

        return (
          <MindmapNodePill
            key={node.id}
            node={node}
            accent={accent}
            isRoot={node.depth === 0}
            isNodeSelected={isNodeSelected}
            isNodeEditing={isNodeEditing}
            isDropTarget={isDropTarget}
            isDraggingSelf={isDraggingSelf}
            readOnly={readOnly}
            onPointerDown={(e) => {
              if (readOnly) return
              e.stopPropagation()
              onSelectNode(node.id)
              if (node.depth === 0) {
                onPointerDown(e)
              } else {
                onStartNodeDrag(node.id, e)
              }
            }}
            onDoubleClick={(e) => {
              if (readOnly) return
              e.stopPropagation()
              onStartEditNode(node.id)
            }}
            onPointerEnter={() => {
              if (reparentDrag && reparentDrag.sourceNodeId !== node.id) {
                onHoverDropTarget(node.id)
              }
            }}
            onPointerLeave={() => {
              if (reparentDrag && reparentDrag.hoverTargetNodeId === node.id) {
                onHoverDropTarget(null)
              }
            }}
            onCommitText={(txt) => onCommitNodeText(node.id, txt)}
            onCancelEdit={onCancelEdit}
            onToggleCollapse={() => onToggleCollapse(node.id)}
          />
        )
      })}
    </div>
  )
}

function MindmapNodePill({
  node,
  accent,
  isRoot,
  isNodeSelected,
  isNodeEditing,
  isDropTarget,
  isDraggingSelf,
  readOnly,
  onPointerDown,
  onDoubleClick,
  onPointerEnter,
  onPointerLeave,
  onCommitText,
  onCancelEdit,
  onToggleCollapse,
}: {
  node: {
    id: string
    text: string
    xywh: XYWH
    depth: number
    side: "root" | "right" | "left"
    collapsed: boolean
    hasChildren: boolean
  }
  accent: string
  isRoot: boolean
  isNodeSelected: boolean
  isNodeEditing: boolean
  isDropTarget: boolean
  isDraggingSelf: boolean
  readOnly: boolean
  onPointerDown: (e: React.PointerEvent) => void
  onDoubleClick: (e: React.MouseEvent) => void
  onPointerEnter: () => void
  onPointerLeave: () => void
  onCommitText: (txt: string) => void
  onCancelEdit: () => void
  onToggleCollapse: () => void
}) {
  const [draft, setDraft] = React.useState(node.text)
  React.useEffect(() => {
    setDraft(node.text)
  }, [node.text])

  return (
    <div
      data-testid={`mindmap-node-${node.depth === 0 ? "root" : "child"}`}
      data-node-id={node.id}
      onPointerDown={onPointerDown}
      onDoubleClick={onDoubleClick}
      onPointerEnter={onPointerEnter}
      onPointerLeave={onPointerLeave}
      className={cn(
        "absolute flex items-center justify-center rounded-lg border-2 px-3 py-1 text-center font-hand transition-shadow select-none",
        readOnly ? "pointer-events-none" : "pointer-events-auto cursor-grab active:cursor-grabbing",
        isRoot ? "text-base font-bold" : node.depth === 1 ? "text-sm font-bold" : "text-xs font-medium",
        isDraggingSelf && "opacity-55",
      )}
      style={{
        left: node.xywh.x,
        top: node.xywh.y,
        width: node.xywh.w,
        height: node.xywh.h,
        backgroundColor: isRoot
          ? accent
          : `color-mix(in srgb, ${accent} 13%, var(--ll-paper))`,
        borderColor: isDropTarget
          ? "var(--ll-marker)"
          : isNodeSelected
            ? "var(--ll-ink-you)"
            : accent,
        color: isRoot ? "#fffdf8" : "var(--ll-ink)",
        boxShadow: isDropTarget
          ? "0 0 0 4px color-mix(in srgb, var(--ll-marker) 35%, transparent)"
          : isNodeSelected
            ? "0 0 0 3px color-mix(in srgb, var(--ll-ink-you) 30%, transparent), var(--ll-shadow-card)"
            : "var(--ll-shadow-slip)",
      }}
    >
      {isNodeEditing ? (
        <input
          autoFocus
          data-testid="mindmap-node-input"
          value={draft}
          onPointerDown={(e) => e.stopPropagation()}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => onCommitText(draft.trim() || node.text)}
          onKeyDown={(e) => {
            e.stopPropagation()
            if (e.key === "Enter") {
              e.preventDefault()
              onCommitText(draft.trim() || node.text)
            } else if (e.key === "Escape") {
              e.preventDefault()
              onCancelEdit()
            }
          }}
          className="w-full bg-transparent text-center focus:outline-none"
          style={{ color: isRoot ? "#fffdf8" : "var(--ll-ink)" }}
        />
      ) : (
        <span className="line-clamp-3 leading-tight">{node.text}</span>
      )}

      {/* Collapse / Expand (+/-) Badge */}
      {node.hasChildren && !readOnly && (
        <button
          type="button"
          data-testid="mindmap-collapse-btn"
          aria-label={node.collapsed ? "Expand subtree" : "Collapse subtree"}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation()
            onToggleCollapse()
          }}
          className={cn(
            "absolute top-1/2 flex size-5 -translate-y-1/2 items-center justify-center rounded-full border bg-slip font-mono text-[11px] font-bold text-ink shadow-xs transition-transform hover:scale-110",
            node.side === "left" ? "-left-3" : "-right-3",
          )}
          style={{ borderColor: accent }}
        >
          {node.collapsed ? "+" : "−"}
        </button>
      )}
    </div>
  )
}

// -----------------------------------------------------------------------------
// Media / Database / Doc Embed Element
// -----------------------------------------------------------------------------

function MediaEmbedContent({
  workspaceId,
  block,
  databases,
  allDocs,
  readOnly,
  onOpenDoc,
  renderDatabase,
}: {
  workspaceId: string
  block: Block | undefined
  databases: Record<string, DatabaseModel>
  allDocs: readonly DocSummary[]
  readOnly: boolean
  onOpenDoc: WorldElementsProps["onOpenDoc"]
  renderDatabase?: (databaseId: string) => React.ReactNode
}) {
  if (!block) {
    return (
      <Paper
        stock="card"
        tilt={false}
        className="flex size-full items-center justify-center border border-dashed border-pencil-mark p-4 font-hand text-sm text-ink-muted"
      >
        Embedded block unavailable
      </Paper>
    )
  }

  if (block.kind.type === "image") {
    const src = getBlobUrl(block.kind.blobHash, workspaceId)
    return (
      <Paper
        stock="photo"
        tilt={false}
        shadow="card"
        tape="corner"
        className="flex size-full flex-col overflow-hidden border border-pencil-mark/40 p-2.5"
      >
        <div className="min-h-0 flex-1 overflow-hidden rounded-xs bg-paper-shade">
          <img
            src={src}
            alt={block.kind.caption || "Canvas image"}
            draggable={false}
            className="size-full object-contain"
          />
        </div>
        {block.kind.caption && (
          <div className="pt-2 text-center font-script text-sm text-ink-soft">
            {block.kind.caption}
          </div>
        )}
      </Paper>
    )
  }

  if (block.kind.type === "database") {
    const db = databases[block.kind.databaseId]
    return (
      <Paper
        stock="ledger"
        tilt={false}
        shadow="paper"
        className="flex size-full flex-col overflow-hidden rounded-xs border border-pencil-mark/50"
      >
        <div className="flex shrink-0 items-center gap-2 border-b border-pencil-mark/30 bg-paper-shade/50 px-3 py-1.5">
          <Icon name="table" size={14} className="text-ink-you" />
          <span className="truncate font-hand text-xs font-bold text-ink">
            {db?.title ?? "Embedded Database"}
          </span>
        </div>
        <div
          className="min-h-0 flex-1 overflow-auto p-2"
          onPointerDown={(e) => {
            if (!readOnly) e.stopPropagation()
          }}
        >
          {renderDatabase ? (
            renderDatabase(block.kind.databaseId)
          ) : db ? (
            <div className="grid gap-1 font-hand text-xs text-ink">
              <div className="text-ink-muted">
                {db.rows.length} rows · {db.columns.length} columns
              </div>
              {db.rows.slice(0, 6).map((row) => {
                const titleCol = db.columns.find((c) => c.columnType.type === "title") ?? db.columns[0]
                const cell = titleCol ? row.cells[titleCol.id] : undefined
                const text =
                  cell && cell.type === "text"
                    ? cell.value
                    : cell && cell.type === "richText"
                      ? cell.value.map((s) => s.text).join("")
                      : "Untitled row"
                return (
                  <div key={row.id} className="truncate rounded bg-paper/70 px-2 py-1">
                    {text}
                  </div>
                )
              })}
            </div>
          ) : (
            <div className="p-3 text-xs text-ink-muted">Database not loaded.</div>
          )}
        </div>
      </Paper>
    )
  }

  if (block.kind.type === "embedDoc") {
    const targetDocId = block.kind.targetDocId
    const target = allDocs.find((d) => d.id === targetDocId)
    return (
      <Paper
        stock="index-card"
        tilt={false}
        shadow="card"
        className="flex size-full flex-col justify-between border border-pencil-mark/50 p-4"
      >
        <div className="grid gap-1">
          <div className="flex items-center gap-1.5 text-ink-you">
            <Icon name="book-open" size={15} />
            <span className="font-hand text-xs font-bold uppercase tracking-wide">
              Linked Document
            </span>
          </div>
          <div className="font-script text-xl font-bold text-ink">
            {target?.title ?? "Untitled Document"}
          </div>
          {target?.excerpt && (
            <p className="line-clamp-3 font-hand text-xs text-ink-muted">{target.excerpt}</p>
          )}
        </div>
        {!readOnly && (
          <button
            type="button"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              e.stopPropagation()
              onOpenDoc(targetDocId, { mode: target?.primaryMode })
            }}
            className="inline-flex w-fit items-center gap-1 rounded bg-accent px-2.5 py-1 font-hand text-xs font-bold text-ink hover:opacity-90"
          >
            <Icon name="external-link" size={12} />
            <span>Open Document</span>
          </button>
        )}
      </Paper>
    )
  }

  return (
    <Paper
      stock="card"
      tilt={false}
      className="flex size-full items-center justify-center border border-pencil-mark/50 p-3 font-hand text-sm text-ink"
    >
      {block.content.map((s) => s.text).join("") || "Media Embed"}
    </Paper>
  )
}
