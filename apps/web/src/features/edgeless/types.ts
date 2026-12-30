import type React from "react"
import type {
  ConnectorMode,
  CustomPropertyDef,
  DatabaseModel,
  Doc,
  DocMode,
  DocSummary,
  EdgelessBackground,
  ElementId,
  FontFamily,
  FramePreset,
  MindmapLayout,
  MindmapStyle,
  PaperStock,
  PenKind,
  PointStyle,
  ShapeStyle,
  ShapeType,
  StickyColor,
  Tag,
  TextAlign,
  XYWH,
} from "@/api/types"

export interface EdgelessCanvasProps {
  workspaceId: string
  doc: Doc
  databases: Record<string, DatabaseModel>
  allDocs: DocSummary[]
  tags: Tag[]
  customPropertyDefs: CustomPropertyDef[]
  background: EdgelessBackground
  darkMode: boolean
  focusElementId?: string | null
  onDocMutated: (doc: Doc, databases?: Record<string, DatabaseModel>) => void
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
  onCreateLinkedDoc: (title: string) => Promise<Doc>
  onUndo: () => Promise<void>
  onRedo: () => Promise<void>
  canUndo: boolean
  canRedo: boolean
  presentationRequest?: number
  onSwitchToPageMode?: () => void
  renderNoteEditor?: (noteBlockId: string) => React.ReactNode
  renderDatabase?: (databaseId: string) => React.ReactNode
}

export type EdgelessTool =
  | "select"
  | "hand"
  | "note"
  | "sticky"
  | "text"
  | "shape"
  | "connector"
  | "brush"
  | "highlighter"
  | "eraser"
  | "mindmap"
  | "frame"

export type TransformHandle =
  | "nw"
  | "n"
  | "ne"
  | "e"
  | "se"
  | "s"
  | "sw"
  | "w"
  | "rotate"

export interface SmartGuide {
  orientation: "v" | "h"
  pos: number
  from: number
  to: number
}

export interface MarqueeRect {
  x: number
  y: number
  w: number
  h: number
}

export interface DraftConnector {
  sourceElementId: ElementId | null
  sourceAnchor: [number, number]
  sourcePoint: [number, number]
  currentPoint: [number, number]
  hoverTargetId: ElementId | null
  hoverTargetAnchor: [number, number] | null
}

export interface DraftBrush {
  kind: "brush" | "highlighter"
  penKind: PenKind
  color: string
  strokeWidth: number
  points: [number, number, number][]
}

export interface ToolDefaults {
  stickyColor: StickyColor
  shapeType: ShapeType
  shapeStyle: ShapeStyle
  shapeFill: string | null
  shapeStroke: string
  shapeStrokeWidth: number
  shapeDashed: boolean
  connectorMode: ConnectorMode
  connectorFront: PointStyle
  connectorRear: PointStyle
  connectorStroke: string
  connectorStrokeWidth: number
  connectorDashed: boolean
  penKind: PenKind
  brushColor: string
  brushWidth: number
  highlighterColor: string
  highlighterWidth: number
  framePreset: FramePreset
  textFontSize: number
  textFontFamily: FontFamily
  textColor: string
  textAlign: TextAlign
  mindmapLayout: MindmapLayout
  mindmapStyle: MindmapStyle
  noteStock: PaperStock
}

export interface ColorSwatch {
  id: string
  label: string
  hex: string
  darkHex?: string
}

export const INK_SWATCHES: readonly ColorSwatch[] = [
  { id: "ink", label: "Ink", hex: "#2a2420", darkHex: "#ece6d9" },
  { id: "ink-you", label: "Cobalt", hex: "#2c4f9e", darkHex: "#82b4f5" },
  { id: "marker", label: "Terracotta", hex: "#df6b3c", darkHex: "#e87a4e" },
  { id: "red", label: "Vermilion", hex: "#c2412d", darkHex: "#f28472" },
  { id: "green", label: "Forest", hex: "#3b7a4b", darkHex: "#7ec992" },
  { id: "teal", label: "Teal", hex: "#2fb1a3", darkHex: "#52c9bc" },
  { id: "grape", label: "Grape", hex: "#8f6fd6", darkHex: "#b093eb" },
  { id: "pencil", label: "Graphite", hex: "#6b6660", darkHex: "#a39e94" },
]

export const FILL_SWATCHES: readonly (ColorSwatch & { value: string | null })[] = [
  { id: "none", label: "Transparent", hex: "transparent", value: null },
  { id: "paper", label: "Paper", hex: "#f8f5ee", darkHex: "#2a2f33", value: "#f8f5ee" },
  { id: "card", label: "Cream Card", hex: "#fbf6e9", darkHex: "#31363b", value: "#fbf6e9" },
  { id: "check", label: "Sage", hex: "#dfe9d8", darkHex: "#24342c", value: "#dfe9d8" },
  { id: "pad", label: "Butter", hex: "#f8f2de", darkHex: "#3e3722", value: "#f8f2de" },
  { id: "blue", label: "Sky Wash", hex: "#dce9f7", darkHex: "#233547", value: "#dce9f7" },
  { id: "pink", label: "Blush", hex: "#f8deda", darkHex: "#442a2e", value: "#f8deda" },
  { id: "kraft", label: "Kraft", hex: "#dcc8a3", darkHex: "#3f3629", value: "#dcc8a3" },
]

export const HIGHLIGHTER_SWATCHES: readonly ColorSwatch[] = [
  { id: "hi", label: "Lemon Hi", hex: "#f8dc4c" },
  { id: "grass", label: "Mint Hi", hex: "#9be08a" },
  { id: "bubblegum", label: "Rose Hi", hex: "#f7a8c8" },
  { id: "sky", label: "Sky Hi", hex: "#8ed0f7" },
  { id: "tangerine", label: "Peach Hi", hex: "#f9bc7c" },
]

export const STICKY_COLORS: readonly {
  id: StickyColor
  label: string
  cssVar: string
  hex: string
}[] = [
  { id: "yellow", label: "Yellow", cssVar: "var(--ll-sticky-yellow)", hex: "#f7e38a" },
  { id: "green", label: "Green", cssVar: "var(--ll-sticky-green)", hex: "#cfe6a8" },
  { id: "orange", label: "Orange", cssVar: "var(--ll-sticky-orange)", hex: "#f7c08e" },
  { id: "pink", label: "Pink", cssVar: "var(--ll-sticky-pink)", hex: "#f6b8b0" },
  { id: "blue", label: "Blue", cssVar: "var(--ll-sticky-blue)", hex: "#bcd8f0" },
]

export const NOTE_STOCK_OPTIONS: readonly { id: PaperStock; label: string }[] = [
  { id: "paper", label: "Paper" },
  { id: "index-card", label: "Index Card" },
  { id: "graph", label: "Graph" },
  { id: "dot-grid", label: "Dot Grid" },
  { id: "pad", label: "Legal Pad" },
  { id: "ledger", label: "Ledger" },
  { id: "kraft", label: "Kraft" },
  { id: "card", label: "Cardstock" },
  { id: "slip", label: "Slip" },
  { id: "parchment", label: "Parchment" },
]

export const FRAME_PRESETS: readonly {
  id: FramePreset
  label: string
  w: number
  h: number
}[] = [
  { id: "presentation16x9", label: "16:9 Slide", w: 960, h: 540 },
  { id: "presentation4x3", label: "4:3 Slide", w: 800, h: 600 },
  { id: "a4Landscape", label: "A4 Landscape", w: 1123, h: 794 },
  { id: "a4Portrait", label: "A4 Portrait", w: 794, h: 1123 },
  { id: "square", label: "Square", w: 720, h: 720 },
  { id: "custom", label: "Custom", w: 680, h: 460 },
]

export const DEFAULT_TOOL_DEFAULTS: ToolDefaults = {
  stickyColor: "yellow",
  shapeType: "roundedRect",
  shapeStyle: "scribbled",
  shapeFill: "#fbf6e9",
  shapeStroke: "#2a2420",
  shapeStrokeWidth: 2,
  shapeDashed: false,
  connectorMode: "curve",
  connectorFront: "none",
  connectorRear: "arrow",
  connectorStroke: "#2c4f9e",
  connectorStrokeWidth: 2,
  connectorDashed: false,
  penKind: "felt",
  brushColor: "#2a2420",
  brushWidth: 3,
  highlighterColor: "#f8dc4c",
  highlighterWidth: 18,
  framePreset: "presentation16x9",
  textFontSize: 20,
  textFontFamily: "hand",
  textColor: "#2a2420",
  textAlign: "left",
  mindmapLayout: "balanced",
  mindmapStyle: "one",
  noteStock: "index-card",
}

export interface MindmapNodeBox {
  id: string
  text: string
  xywh: XYWH
  depth: number
  side: "root" | "right" | "left"
  collapsed: boolean
  hasChildren: boolean
  color: string
}

export interface MindmapBranch {
  fromId: string
  toId: string
  svgPath: string
  color: string
}

export interface MindmapLayoutResult {
  nodes: MindmapNodeBox[]
  branches: MindmapBranch[]
  bounds: XYWH
}
