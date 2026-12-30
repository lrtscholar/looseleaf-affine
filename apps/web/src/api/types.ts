/**
 * Looseleaf AFFiNE RPC & Domain Type Definitions.
 *
 * Canonical 1:1 TypeScript mirror of `crates/la-model/src/*.rs` and `docs/API_CONTRACT.md`,
 * including all Serde tag/content discriminators and camelCase / kebab-case wire names.
 */

// -----------------------------------------------------------------------------
// Primitives & Identifiers
// -----------------------------------------------------------------------------

export type WorkspaceId = string
export type DocId = string
export type BlockId = string
export type ElementId = string
export type DatabaseId = string
/** RFC 3339 / ISO 8601 UTC timestamp string (`chrono::DateTime<Utc>`). */
export type IsoDateTime = string
/** Calendar date string in ISO `YYYY-MM-DD` format. */
export type IsoDate = string

// -----------------------------------------------------------------------------
// Workspace & Appearance (`workspace.rs`)
// -----------------------------------------------------------------------------

export type Theme = "lightDesk" | "darkChalkboard" | "forest" | "zine"

/** Looseleaf paper stock name (`kebab-case` on the wire to match `<Paper stock="..." />`). */
export type PaperStock =
  | "paper"
  | "card"
  | "slip"
  | "index-card"
  | "graph"
  | "dot-grid"
  | "check"
  | "ledger"
  | "pad"
  | "kraft"
  | "napkin"
  | "sticky-yellow"
  | "sticky-green"
  | "sticky-orange"
  | "sticky-pink"
  | "sticky-blue"
  | "photo"
  | "parchment"
  | "receipt"

export type Density = "comfortable" | "compact" | "calm"

export type ReducedMotion = "system" | "reduce" | "full"

export type FontFamily = "hand" | "script" | "type" | "mono" | "sans" | "serif"

export type DefaultDocMode = "page" | "edgeless" | "ask"

export type EdgelessBackground = "dotGrid" | "graph" | "blank" | "desk"

export interface WorkspaceMeta {
  name: string
  icon: string | null
  description: string
  avatarBlobHash: string | null
}

export interface WorkspaceSettings {
  theme: Theme
  paperStock: PaperStock
  density: Density
  reducedMotion: ReducedMotion
  fontFamily: FontFamily
  fontSize: number
  defaultDocMode: DefaultDocMode
  fullWidthDefault: boolean
  displayDocInfo: boolean
  displayBacklinks: boolean
  codeLineNumbers: boolean
  autoTitleWithDate: boolean
  dateTitleFormat: string
  defaultDocTemplateId: DocId | null
  defaultJournalTemplateId: DocId | null
  /** 0 = Sunday, 1 = Monday, ..., 6 = Saturday. */
  calendarFirstDayOfWeek: number
  edgelessBackground: EdgelessBackground
  spellcheck: boolean
  autoSnapshotIntervalMins: number
}

export interface Workspace {
  id: WorkspaceId
  meta: WorkspaceMeta
  settings: WorkspaceSettings
  customProperties: CustomPropertyDef[]
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

// -----------------------------------------------------------------------------
// Documents, Custom Properties, Comments, Snapshots & Blobs (`doc.rs`)
// -----------------------------------------------------------------------------

export type DocMode = "page" | "edgeless"

export type CustomPropertyType = "text" | "number" | "checkbox" | "date" | "tags"

export interface CustomPropertyDef {
  id: string
  name: string
  propertyType: CustomPropertyType
  icon: string | null
  order: number
}

export type CustomPropertyValue =
  | { type: "text"; value: string }
  | { type: "number"; value: number }
  | { type: "checkbox"; value: boolean }
  | { type: "date"; value: string }
  | { type: "tags"; value: string[] }

export interface CommentReply {
  id: string
  author: string
  body: string
  createdAt: IsoDateTime
}

export interface LocalComment {
  id: string
  docId: DocId
  blockId: BlockId | null
  anchorQuote: string | null
  author: string
  body: string
  resolved: boolean
  replies: CommentReply[]
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export interface DocMeta {
  title: string
  icon: string | null
  coverBlobHash: string | null
  primaryMode: DocMode
  paperStock: PaperStock | null
  fullWidth: boolean | null
  tags: string[]
  folderId: string | null
  favorite: boolean
  isTemplate: boolean
  isJournal: boolean
  /** ISO date string (`YYYY-MM-DD`) when `isJournal === true`. */
  journalDate: IsoDate | null
  trashed: boolean
  trashedAt: IsoDateTime | null
  /** Map of `CustomPropertyDef.id` -> value. */
  properties: Record<string, CustomPropertyValue>
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export interface Doc {
  id: DocId
  workspaceId: WorkspaceId
  meta: DocMeta
  rootBlockIds: BlockId[]
  blocks: Record<BlockId, Block>
  elements: Record<ElementId, EdgelessElement>
  viewport: Viewport
  comments: LocalComment[]
  revision: number
}

export interface DocSummary {
  id: DocId
  workspaceId: WorkspaceId
  title: string
  icon: string | null
  primaryMode: DocMode
  tags: string[]
  folderId: string | null
  favorite: boolean
  isTemplate: boolean
  isJournal: boolean
  journalDate: IsoDate | null
  trashed: boolean
  trashedAt: IsoDateTime | null
  excerpt: string
  wordCount: number
  blockCount: number
  elementCount: number
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export interface DocSnapshotMeta {
  id: string
  docId: DocId
  workspaceId: WorkspaceId
  label: string | null
  revision: number
  createdAt: IsoDateTime
}

export interface DocSnapshot {
  meta: DocSnapshotMeta
  doc: Doc
}

export interface BlobMeta {
  hash: string
  workspaceId: WorkspaceId
  filename: string
  mime: string
  sizeBytes: number
  createdAt: IsoDateTime
}

export interface BlobData {
  meta: BlobMeta
  dataBase64: string
}

// -----------------------------------------------------------------------------
// Page Blocks & Rich Text (`block.rs`)
// -----------------------------------------------------------------------------

export type TextAlign = "left" | "center" | "right"

export type CodePreviewMode = "code" | "preview" | "split"

export type EmbedDocStyle = "card" | "syncedBlock" | "link"

export type WebEmbedProvider =
  | "generic"
  | "youtube"
  | "vimeo"
  | "figma"
  | "github"
  | "loom"
  | "excalidraw"
  | "pdf"

export interface TextMarks {
  bold?: boolean
  italic?: boolean
  underline?: boolean
  strike?: boolean
  code?: boolean
  color?: string
  highlight?: string
  link?: string
  inlineLatex?: string
  docRef?: DocId
  dateRef?: IsoDate
  commentId?: string
}

export interface RichTextSpan {
  text: string
  marks: TextMarks
}

export type BlockKind =
  | { type: "paragraph" }
  | { type: "heading"; level: number; collapsed: boolean }
  | { type: "bulletedList"; collapsed: boolean }
  | { type: "numberedList"; collapsed: boolean }
  | { type: "todoList"; checked: boolean; collapsed: boolean }
  | { type: "quote" }
  | { type: "callout"; icon: string; tone: string }
  | {
      type: "code"
      language: string
      caption: string
      lineNumbers: boolean
      wrap: boolean
      previewMode: CodePreviewMode
    }
  | { type: "latex"; equation: string }
  | { type: "divider" }
  | {
      type: "image"
      blobHash: string
      caption: string
      width: number | null
      height: number | null
      rotation: number
    }
  | {
      type: "attachment"
      blobHash: string
      filename: string
      mime: string
      sizeBytes: number
    }
  | {
      type: "bookmark"
      url: string
      title: string
      description: string
      iconUrl: string | null
    }
  | {
      type: "simpleTable"
      headers: boolean
      rows: RichTextSpan[][][]
      alignments: TextAlign[]
    }
  | { type: "database"; databaseId: DatabaseId }
  | { type: "embedDoc"; targetDocId: DocId; style: EmbedDocStyle }
  | { type: "surfaceRef"; targetElementId: ElementId; caption: string }
  | { type: "embedWeb"; url: string; provider: WebEmbedProvider; title: string }
  | {
      type: "noteContainer"
      title: string | null
      paperStock: PaperStock | null
      showInPage: boolean
    }

export interface Block {
  id: BlockId
  parentId: BlockId | null
  kind: BlockKind
  content: RichTextSpan[]
  children: BlockId[]
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

// -----------------------------------------------------------------------------
// Edgeless Canvas (`canvas.rs`)
// -----------------------------------------------------------------------------

export interface XYWH {
  x: number
  y: number
  w: number
  h: number
}

export interface Viewport {
  x: number
  y: number
  zoom: number
}

export type StickyColor = "yellow" | "green" | "orange" | "pink" | "blue"

export type ShapeType = "rect" | "roundedRect" | "ellipse" | "diamond" | "triangle"

export type ShapeStyle = "scribbled" | "general"

export type ConnectorMode = "straight" | "orthogonal" | "curve"

export type PointStyle = "none" | "arrow" | "triangle" | "circle" | "diamond"

export type ConnectorEndpoint =
  | { kind: "element"; elementId: ElementId; anchor: [number, number] }
  | { kind: "point"; x: number; y: number }

export type PenKind = "felt" | "graphite" | "marker"

export type MindmapLayout = "right" | "left" | "balanced"

export type MindmapStyle = "one" | "two" | "three" | "four"

export interface MindmapNode {
  id: string
  text: string
  collapsed: boolean
  color: string | null
  children: MindmapNode[]
}

export type FramePreset =
  | "custom"
  | "presentation16x9"
  | "presentation4x3"
  | "a4Portrait"
  | "a4Landscape"
  | "letter"
  | "square"

export type CanvasAlignment =
  | "left"
  | "centerH"
  | "right"
  | "top"
  | "centerV"
  | "bottom"
  | "distributeH"
  | "distributeV"

export type ZOrderAction = "bringToFront" | "bringForward" | "sendBackward" | "sendToBack"

export type ElementKind =
  | {
      type: "noteCard"
      blockId: BlockId
      stock: PaperStock
      showInPage: boolean
      collapsed: boolean
    }
  | {
      type: "stickyNote"
      text: string
      color: StickyColor
      tilted: boolean
    }
  | {
      type: "edgelessText"
      spans: RichTextSpan[]
      fontSize: number
      fontFamily: FontFamily
      color: string
      align: TextAlign
    }
  | {
      type: "shape"
      shapeType: ShapeType
      style: ShapeStyle
      fill: string | null
      stroke: string
      strokeWidth: number
      dashed: boolean
      text: string
      fontSize: number
      radius: number
    }
  | {
      type: "connector"
      mode: ConnectorMode
      source: ConnectorEndpoint
      target: ConnectorEndpoint
      frontStyle: PointStyle
      rearStyle: PointStyle
      stroke: string
      strokeWidth: number
      dashed: boolean
      label: string | null
      waypoints: [number, number][]
    }
  | {
      type: "brush"
      /** Each point is `[x, y, pressure]`. */
      points: [number, number, number][]
      color: string
      strokeWidth: number
      penKind: PenKind
    }
  | {
      type: "highlighter"
      /** Each point is `[x, y, pressure]`. */
      points: [number, number, number][]
      color: string
      strokeWidth: number
    }
  | {
      type: "mindmap"
      layout: MindmapLayout
      style: MindmapStyle
      root: MindmapNode
    }
  | {
      type: "frame"
      title: string
      background: string | null
      preset: FramePreset
      order: number
    }
  | {
      type: "group"
      title: string
      childIds: ElementId[]
    }
  | {
      type: "mediaEmbed"
      blockId: BlockId
    }

export interface EdgelessElement {
  id: ElementId
  xywh: XYWH
  rotate: number
  zIndex: number
  locked: boolean
  opacity: number
  groupId: ElementId | null
  frameId: ElementId | null
  kind: ElementKind
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

// -----------------------------------------------------------------------------
// Structured Inline Databases (`database.rs`)
// -----------------------------------------------------------------------------

export type NumberFormat =
  | { type: "plain" }
  | { type: "percent" }
  | { type: "currency"; code: string }

export interface SelectOption {
  id: string
  label: string
  color: string
}

export type DbColumnType =
  | { type: "title" }
  | { type: "text" }
  | { type: "number"; format: NumberFormat }
  | { type: "select"; options: SelectOption[] }
  | { type: "multiSelect"; options: SelectOption[] }
  | { type: "checkbox" }
  | { type: "date" }
  | { type: "progress" }
  | { type: "link" }
  | { type: "createdTime" }
  | { type: "updatedTime" }
  | { type: "image" }

export interface DbColumn {
  id: string
  name: string
  columnType: DbColumnType
  width: number
}

export type DbCellValue =
  | { type: "empty" }
  | { type: "text"; value: string }
  | { type: "richText"; value: RichTextSpan[] }
  | { type: "number"; value: number }
  | { type: "select"; value: string | null }
  | { type: "multiSelect"; value: string[] }
  | { type: "checkbox"; value: boolean }
  | {
      type: "date"
      value: { start: string; end: string | null; includeTime: boolean }
    }
  | { type: "progress"; value: number }
  | { type: "link"; value: { url: string; title: string | null } }
  | { type: "timestamp"; value: IsoDateTime }
  | { type: "image"; value: { blobHash: string; alt: string } }

export interface DbRow {
  id: string
  docId: DocId | null
  cells: Record<string, DbCellValue>
  order: number
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export interface DbFilter {
  columnId: string
  method: FilterMethod
  value: FilterValue | null
}

export interface DbSort {
  columnId: string
  direction: SortDirection
}

export interface DbGroupBy {
  columnId: string
  direction: SortDirection
  hideEmpty: boolean
}

export type DbViewKind = "table" | "kanban" | "calendar" | "gallery" | "list"

export interface DbView {
  id: string
  name: string
  kind: DbViewKind
  filters: DbFilter[]
  sorts: DbSort[]
  groupBy: DbGroupBy | null
  hiddenColumnIds: string[]
  columnWidths: Record<string, number>
  dateColumnId: string | null
  coverColumnId: string | null
}

export interface DatabaseModel {
  id: DatabaseId
  workspaceId: WorkspaceId
  docId: DocId
  title: string
  columns: DbColumn[]
  rows: DbRow[]
  views: DbView[]
  activeViewId: string
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export interface DatabaseRowGroup {
  key: string
  label: string
  rows: DbRow[]
}

export interface QueriedDatabaseView {
  databaseId: DatabaseId
  viewId: string
  groups: DatabaseRowGroup[]
  totalRows: number
}

// -----------------------------------------------------------------------------
// Organization, Collections, Folders, Tags, Graph & Search (`organize.rs`)
// -----------------------------------------------------------------------------

export type FilterMethod =
  | "after"
  | "before"
  | "between"
  | "last3Days"
  | "last7Days"
  | "last15Days"
  | "last30Days"
  | "thisWeek"
  | "thisMonth"
  | "thisQuarter"
  | "thisYear"
  | "includeAll"
  | "includeAnyOf"
  | "notIncludeAll"
  | "notIncludeAnyOf"
  | "is"
  | "isNot"
  | "isEmpty"
  | "isNotEmpty"
  | "eq"
  | "neq"
  | "gt"
  | "lt"
  | "gte"
  | "lte"
  | "contains"
  | "notContains"
  | "startsWith"
  | "endsWith"

export type FilterValue =
  | { type: "string"; value: string }
  | { type: "strings"; value: string[] }
  | { type: "number"; value: number }
  | { type: "bool"; value: boolean }
  | { type: "date"; value: string }
  | { type: "dateRange"; value: { start: string; end: string } }

export type RuleField =
  | { kind: "title" }
  | { kind: "tags" }
  | { kind: "primaryMode" }
  | { kind: "createdAt" }
  | { kind: "updatedAt" }
  | { kind: "favorite" }
  | { kind: "folderId" }
  | { kind: "isJournal" }
  | { kind: "journalDate" }
  | { kind: "hasBacklinks" }
  | { kind: "customProperty"; propertyId: string }

export interface CollectionRule {
  field: RuleField
  method: FilterMethod
  value: FilterValue | null
}

export type SortDirection = "asc" | "desc"

export interface GroupByParams {
  field: RuleField
  direction: SortDirection
}

export interface OrderByParams {
  field: RuleField
  direction: SortDirection
}

export interface Collection {
  id: string
  workspaceId: WorkspaceId
  name: string
  icon: string | null
  allowList: DocId[]
  rules: CollectionRule[]
  matchAll: boolean
  groupBy: GroupByParams | null
  orderBy: OrderByParams | null
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export interface DocGroup {
  key: string
  label: string
  docs: DocSummary[]
}

export interface EvaluatedCollection {
  collectionId: string
  groups: DocGroup[]
  totalDocs: number
}

export interface Tag {
  id: string
  workspaceId: WorkspaceId
  name: string
  color: string
  createdAt: IsoDateTime
}

export interface FolderNode {
  id: string
  workspaceId: WorkspaceId
  parentId: string | null
  name: string
  icon: string | null
  order: number
  createdAt: IsoDateTime
  updatedAt: IsoDateTime
}

export type FavoriteTarget =
  | { kind: "doc"; docId: DocId }
  | { kind: "collection"; collectionId: string }
  | { kind: "folder"; folderId: string }
  | { kind: "tag"; tagId: string }

export interface FavoriteItem {
  id: string
  workspaceId: WorkspaceId
  target: FavoriteTarget
  order: number
  createdAt: IsoDateTime
}

export type LinkEdgeKind = "docRef" | "embedDoc"

export interface LinkGraphNode {
  docId: DocId
  title: string
  icon: string | null
  primaryMode: DocMode
  tags: string[]
  isJournal: boolean
  inDegree: number
  outDegree: number
}

export interface LinkGraphEdge {
  sourceDocId: DocId
  targetDocId: DocId
  blockId: BlockId | null
  kind: LinkEdgeKind
}

export interface LinkGraph {
  nodes: LinkGraphNode[]
  edges: LinkGraphEdge[]
}

export interface BacklinkItem {
  sourceDocId: DocId
  sourceTitle: string
  sourceIcon: string | null
  blockId: BlockId | null
  snippet: string
  kind: LinkEdgeKind
}

export interface SearchQuery {
  query: string
  tagIds?: string[]
  mode?: DocMode | null
  includeTrashed?: boolean
  limit?: number | null
  offset?: number | null
}

export interface SearchHit {
  docId: DocId
  title: string
  icon: string | null
  primaryMode: DocMode
  blockId: BlockId | null
  elementId: ElementId | null
  snippet: string
  score: number
  updatedAt: IsoDateTime
}

// -----------------------------------------------------------------------------
// RPC Wire Protocol (`rpc.rs`)
// -----------------------------------------------------------------------------

export type ExportFormat = "markdown" | "html" | "json" | "svg"

export type ImportFormat = "markdown" | "html" | "json"

export interface ExportedFile {
  filename: string
  mime: string
  contentUtf8?: string
  contentBase64?: string
}

export interface ImportedDocResult {
  doc: Doc
  warnings: string[]
}

export interface ExportedWorkspaceZip {
  filename: string
  sizeBytes: number
  archiveBase64: string
}

export interface ImportedWorkspaceResult {
  workspace: Workspace
  docCount: number
  databaseCount: number
  blobCount: number
  warnings: string[]
}

export interface UndoRedoResult {
  doc: Doc
  applied: boolean
  canUndo: boolean
  canRedo: boolean
}

export interface HealthInfo {
  version: string
  engine: string
  localOnly: boolean
}

export type ErrorCode =
  | "invalidRequest"
  | "notFound"
  | "conflict"
  | "validationFailed"
  | "storageError"
  | "ioError"
  | "internalError"

export type RpcRequest =
  // System
  | { op: "ping" }
  // Workspaces & Settings
  | { op: "listWorkspaces" }
  | {
      op: "createWorkspace"
      params: { name: string; icon?: string | null; description?: string | null }
    }
  | { op: "getWorkspace"; params: { workspaceId: WorkspaceId } }
  | { op: "updateWorkspaceMeta"; params: { workspaceId: WorkspaceId; meta: WorkspaceMeta } }
  | {
      op: "updateWorkspaceSettings"
      params: { workspaceId: WorkspaceId; settings: WorkspaceSettings }
    }
  | { op: "deleteWorkspace"; params: { workspaceId: WorkspaceId } }
  | {
      op: "upsertCustomPropertyDef"
      params: { workspaceId: WorkspaceId; def: CustomPropertyDef }
    }
  | {
      op: "deleteCustomPropertyDef"
      params: { workspaceId: WorkspaceId; propertyId: string }
    }
  // Docs, Journals & Templates
  | {
      op: "listDocs"
      params: {
        workspaceId: WorkspaceId
        includeTrashed?: boolean
        folderId?: string | null
        tagId?: string | null
        templatesOnly?: boolean
        journalsOnly?: boolean
      }
    }
  | {
      op: "createDoc"
      params: {
        workspaceId: WorkspaceId
        title?: string | null
        mode?: DocMode | null
        folderId?: string | null
        templateId?: DocId | null
        tags?: string[]
        isTemplate?: boolean
      }
    }
  | { op: "getDoc"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "updateDocMeta"; params: { workspaceId: WorkspaceId; docId: DocId; meta: DocMeta } }
  | { op: "duplicateDoc"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "trashDoc"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "restoreDoc"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "deleteDocPermanently"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "emptyTrash"; params: { workspaceId: WorkspaceId } }
  | { op: "getOrCreateJournal"; params: { workspaceId: WorkspaceId; date: IsoDate } }
  | {
      op: "listJournalsByMonth"
      params: { workspaceId: WorkspaceId; year: number; month: number }
    }
  | {
      op: "saveDocAsTemplate"
      params: { workspaceId: WorkspaceId; docId: DocId; title?: string | null }
    }
  // Page Blocks
  | {
      op: "insertBlock"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        parentId?: BlockId | null
        afterBlockId?: BlockId | null
        kind: BlockKind
        content?: RichTextSpan[]
      }
    }
  | {
      op: "updateBlock"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        blockId: BlockId
        kind?: BlockKind | null
        content?: RichTextSpan[] | null
      }
    }
  | {
      op: "moveBlock"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        blockId: BlockId
        newParentId?: BlockId | null
        index: number
      }
    }
  | { op: "deleteBlock"; params: { workspaceId: WorkspaceId; docId: DocId; blockId: BlockId } }
  | {
      op: "replaceDocBlocks"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        rootBlockIds: BlockId[]
        blocks: Record<BlockId, Block>
      }
    }
  // Edgeless Canvas
  | {
      op: "upsertElement"
      params: { workspaceId: WorkspaceId; docId: DocId; element: EdgelessElement }
    }
  | {
      op: "batchUpsertElements"
      params: { workspaceId: WorkspaceId; docId: DocId; elements: EdgelessElement[] }
    }
  | {
      op: "deleteElements"
      params: { workspaceId: WorkspaceId; docId: DocId; elementIds: ElementId[] }
    }
  | {
      op: "updateViewport"
      params: { workspaceId: WorkspaceId; docId: DocId; viewport: Viewport }
    }
  | {
      op: "alignElements"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        elementIds: ElementId[]
        alignment: CanvasAlignment
      }
    }
  | {
      op: "reorderElements"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        elementIds: ElementId[]
        action: ZOrderAction
      }
    }
  | {
      op: "groupElements"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        elementIds: ElementId[]
        title?: string | null
      }
    }
  | {
      op: "ungroupElement"
      params: { workspaceId: WorkspaceId; docId: DocId; groupId: ElementId }
    }
  | {
      op: "autoLayoutMindmap"
      params: { workspaceId: WorkspaceId; docId: DocId; elementId: ElementId }
    }
  | {
      op: "routeConnector"
      params: { workspaceId: WorkspaceId; docId: DocId; elementId: ElementId }
    }
  | {
      op: "exportCanvasSvg"
      params: { workspaceId: WorkspaceId; docId: DocId; frameId?: ElementId | null }
    }
  // Undo / Redo & Snapshots
  | { op: "undo"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "redo"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | {
      op: "createSnapshot"
      params: { workspaceId: WorkspaceId; docId: DocId; label?: string | null }
    }
  | { op: "listSnapshots"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "getSnapshot"; params: { workspaceId: WorkspaceId; snapshotId: string } }
  | {
      op: "restoreSnapshot"
      params: { workspaceId: WorkspaceId; docId: DocId; snapshotId: string }
    }
  // Local Comments
  | {
      op: "addComment"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        blockId?: BlockId | null
        anchorQuote?: string | null
        author: string
        body: string
      }
    }
  | {
      op: "replyComment"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        commentId: string
        author: string
        body: string
      }
    }
  | {
      op: "resolveComment"
      params: {
        workspaceId: WorkspaceId
        docId: DocId
        commentId: string
        resolved: boolean
      }
    }
  | {
      op: "deleteComment"
      params: { workspaceId: WorkspaceId; docId: DocId; commentId: string }
    }
  // Databases
  | {
      op: "createDatabase"
      params: { workspaceId: WorkspaceId; docId: DocId; title: string }
    }
  | { op: "getDatabase"; params: { workspaceId: WorkspaceId; databaseId: DatabaseId } }
  | {
      op: "updateDatabase"
      params: { workspaceId: WorkspaceId; database: DatabaseModel }
    }
  | { op: "deleteDatabase"; params: { workspaceId: WorkspaceId; databaseId: DatabaseId } }
  | {
      op: "addDatabaseColumn"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; column: DbColumn }
    }
  | {
      op: "updateDatabaseColumn"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; column: DbColumn }
    }
  | {
      op: "deleteDatabaseColumn"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; columnId: string }
    }
  | {
      op: "addDatabaseRow"
      params: {
        workspaceId: WorkspaceId
        databaseId: DatabaseId
        cells?: Record<string, DbCellValue>
        createDoc?: boolean
      }
    }
  | {
      op: "updateDatabaseCell"
      params: {
        workspaceId: WorkspaceId
        databaseId: DatabaseId
        rowId: string
        columnId: string
        value: DbCellValue
      }
    }
  | {
      op: "reorderDatabaseRow"
      params: {
        workspaceId: WorkspaceId
        databaseId: DatabaseId
        rowId: string
        newOrder: number
      }
    }
  | {
      op: "deleteDatabaseRow"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; rowId: string }
    }
  | {
      op: "upsertDatabaseView"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; view: DbView }
    }
  | {
      op: "deleteDatabaseView"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; viewId: string }
    }
  | {
      op: "queryDatabaseView"
      params: { workspaceId: WorkspaceId; databaseId: DatabaseId; viewId: string }
    }
  // Organization: Collections, Tags, Folders, Favorites
  | { op: "listCollections"; params: { workspaceId: WorkspaceId } }
  | {
      op: "upsertCollection"
      params: { workspaceId: WorkspaceId; collection: Collection }
    }
  | {
      op: "deleteCollection"
      params: { workspaceId: WorkspaceId; collectionId: string }
    }
  | {
      op: "evaluateCollection"
      params: { workspaceId: WorkspaceId; collectionId: string }
    }
  | { op: "listTags"; params: { workspaceId: WorkspaceId } }
  | { op: "upsertTag"; params: { workspaceId: WorkspaceId; tag: Tag } }
  | { op: "deleteTag"; params: { workspaceId: WorkspaceId; tagId: string } }
  | { op: "listFolders"; params: { workspaceId: WorkspaceId } }
  | { op: "upsertFolder"; params: { workspaceId: WorkspaceId; folder: FolderNode } }
  | { op: "deleteFolder"; params: { workspaceId: WorkspaceId; folderId: string } }
  | { op: "listFavorites"; params: { workspaceId: WorkspaceId } }
  | { op: "upsertFavorite"; params: { workspaceId: WorkspaceId; item: FavoriteItem } }
  | { op: "deleteFavorite"; params: { workspaceId: WorkspaceId; favoriteId: string } }
  // Search & Knowledge Graph
  | { op: "search"; params: { workspaceId: WorkspaceId; query: SearchQuery } }
  | { op: "getBacklinks"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "getLinkGraph"; params: { workspaceId: WorkspaceId } }
  // Blobs & Import / Export
  | { op: "listBlobs"; params: { workspaceId: WorkspaceId } }
  | { op: "deleteBlob"; params: { workspaceId: WorkspaceId; hash: string } }
  | {
      op: "exportDoc"
      params: { workspaceId: WorkspaceId; docId: DocId; format: ExportFormat }
    }
  | {
      op: "importDoc"
      params: {
        workspaceId: WorkspaceId
        format: ImportFormat
        filename: string
        content: string
        folderId?: string | null
      }
    }
  | { op: "exportWorkspaceZip"; params: { workspaceId: WorkspaceId } }
  | {
      op: "importWorkspaceZip"
      params: { archiveBase64: string; workspaceName?: string | null }
    }
  // Phase 2: Local AI, Hybrid RAG, Undoable Agent, Verification & Feedback
  | { op: "getAiStatus"; params: { workspaceId: WorkspaceId } }
  | { op: "updateAiConfig"; params: { workspaceId: WorkspaceId; config: AiConfig } }
  | { op: "discoverLocalProviders"; params: Record<string, never> }
  | { op: "reindexEmbeddings"; params: { workspaceId: WorkspaceId } }
  | {
      op: "hybridRagQuery"
      params: {
        workspaceId: WorkspaceId
        query: string
        scopeDocId?: DocId | null
        limit?: number | null
      }
    }
  | {
      op: "runAgentAction"
      params: {
        workspaceId: WorkspaceId
        docId?: DocId | null
        prompt: string
        actionHint?: AgentActionHint | null
        confirmed?: boolean
      }
    }
  | { op: "runMarginReview"; params: { workspaceId: WorkspaceId; docId: DocId } }
  | { op: "verifyDatabase"; params: { workspaceId: WorkspaceId; databaseId: DatabaseId } }
  | {
      op: "submitAiFeedback"
      params: {
        workspaceId: WorkspaceId
        interactionId: string
        rating: AiFeedbackRating
        reasonTag?: string | null
        note?: string | null
        prompt: string
        outputSummary: string
      }
    }
  | { op: "listAiFeedback"; params: { workspaceId: WorkspaceId; limit?: number | null } }

// -----------------------------------------------------------------------------
// Local AI, Hybrid RAG & Agent (`ai.rs`)
// -----------------------------------------------------------------------------

export type AiProviderKind = "auto" | "localBuiltin" | "openaiCompat"

export interface HardwareProfile {
  os: string
  arch: string
  cpuCores: number
  totalRamGb: number
  recommendedTier: string
  recommendedLlm: string
  recommendedEmbedder: string
  recommendedReranker: string
}

export interface DetectedProvider {
  id: string
  name: string
  kind: AiProviderKind
  endpointUrl: string
  available: boolean
  models: string[]
  latencyMs?: number | null
}

export interface AiConfig {
  providerKind: AiProviderKind
  endpointUrl: string
  modelName: string
  embedModelName: string
  temperature: number
  maxRagChunks: number
  enableLinkGraphBoost: boolean
  enableFeedbackMemory: boolean
}

export interface AiStatus {
  hardwareProfile: HardwareProfile
  providers: DetectedProvider[]
  activeConfig: AiConfig
  indexedChunks: number
  indexedVectors: number
  feedbackCount: number
  mcpCommand: string
}

export interface ReindexStats {
  docsIndexed: number
  chunksIndexed: number
  vectorsStored: number
  dims: number
}

export interface RagCitation {
  index: number
  docId: DocId
  docTitle: string
  blockId?: BlockId | null
  snippet: string
  score: number
  sourceKind: string
}

export interface HybridHit {
  chunkId: string
  docId: DocId
  docTitle: string
  blockId?: BlockId | null
  sourceKind: string
  snippet: string
  ftsRank?: number | null
  vecScore?: number | null
  graphBoost?: number | null
  rrfScore: number
  rerankScore: number
}

export interface RagAnswer {
  interactionId: string
  answerMarkdown: string
  citations: RagCitation[]
  retrievalHits: HybridHit[]
  providerUsed: string
  modelUsed: string
  latencyMs: number
  grounded: boolean
}

export type AgentActionHint =
  | "auto"
  | "outlineToMindmap"
  | "outlineToSlides"
  | "stickiesToKanban"
  | "stickiesToFrames"
  | "nlToCollection"
  | "autoTagAndLink"
  | "verifyDatabase"
  | "marginReview"

export type AgentExecutionStatus = "executed" | "needsConfirmation"

export interface AgentChangeItem {
  kind: string
  targetId: string
  docId?: DocId | null
  label: string
  detail: string
}

export type VerificationWarningSeverity = "info" | "warning" | "error"

export interface VerificationWarning {
  id: string
  severity: VerificationWarningSeverity
  targetId: string
  field?: string | null
  message: string
  suggestedFix?: string | null
}

export interface FollowUpChip {
  label: string
  prompt: string
  actionHint: AgentActionHint
}

export interface AgentExecutionResult {
  interactionId: string
  status: AgentExecutionStatus
  summary: string
  confirmationReason?: string | null
  plannedActions: string[]
  changes: AgentChangeItem[]
  verificationWarnings: VerificationWarning[]
  followUpChips: FollowUpChip[]
  undoDocIds: DocId[]
  providerUsed: string
  latencyMs: number
}

export interface MarginReviewResult {
  interactionId: string
  commentsCreated: LocalComment[]
  warnings: VerificationWarning[]
  summary: string
}

export interface DatabaseVerificationResult {
  checkedRows: number
  warnings: VerificationWarning[]
  summary: string
}

export type AiFeedbackRating = "up" | "down"

export interface AiFeedbackEvent {
  id: string
  workspaceId: WorkspaceId
  interactionId: string
  rating: AiFeedbackRating
  reasonTag?: string | null
  note?: string | null
  prompt: string
  outputSummary: string
  createdAt: IsoDateTime
}

export type RpcData =
  | { kind: "ack" }
  | { kind: "health"; value: HealthInfo }
  | { kind: "workspace"; value: Workspace }
  | { kind: "workspaces"; value: Workspace[] }
  | { kind: "doc"; value: Doc }
  | { kind: "docs"; value: DocSummary[] }
  | { kind: "block"; value: Block }
  | { kind: "element"; value: EdgelessElement }
  | { kind: "elements"; value: EdgelessElement[] }
  | { kind: "viewport"; value: Viewport }
  | { kind: "undoRedo"; value: UndoRedoResult }
  | { kind: "snapshotMeta"; value: DocSnapshotMeta }
  | { kind: "snapshotMetas"; value: DocSnapshotMeta[] }
  | { kind: "snapshot"; value: DocSnapshot }
  | { kind: "comment"; value: LocalComment }
  | { kind: "database"; value: DatabaseModel }
  | { kind: "queriedDatabaseView"; value: QueriedDatabaseView }
  | { kind: "collection"; value: Collection }
  | { kind: "collections"; value: Collection[] }
  | { kind: "evaluatedCollection"; value: EvaluatedCollection }
  | { kind: "tag"; value: Tag }
  | { kind: "tags"; value: Tag[] }
  | { kind: "folder"; value: FolderNode }
  | { kind: "folders"; value: FolderNode[] }
  | { kind: "favorite"; value: FavoriteItem }
  | { kind: "favorites"; value: FavoriteItem[] }
  | { kind: "searchHits"; value: SearchHit[] }
  | { kind: "backlinks"; value: BacklinkItem[] }
  | { kind: "linkGraph"; value: LinkGraph }
  | { kind: "blobs"; value: BlobMeta[] }
  | { kind: "exportedFile"; value: ExportedFile }
  | { kind: "importedDoc"; value: ImportedDocResult }
  | { kind: "exportedWorkspaceZip"; value: ExportedWorkspaceZip }
  | { kind: "importedWorkspace"; value: ImportedWorkspaceResult }
  | { kind: "count"; value: number }
  // Phase 2 AI payloads
  | { kind: "aiStatus"; value: AiStatus }
  | { kind: "aiConfig"; value: AiConfig }
  | { kind: "detectedProviders"; value: DetectedProvider[] }
  | { kind: "reindexStats"; value: ReindexStats }
  | { kind: "ragAnswer"; value: RagAnswer }
  | { kind: "agentExecutionResult"; value: AgentExecutionResult }
  | { kind: "marginReviewResult"; value: MarginReviewResult }
  | { kind: "databaseVerificationResult"; value: DatabaseVerificationResult }
  | { kind: "aiFeedbackEvent"; value: AiFeedbackEvent }
  | { kind: "aiFeedbackList"; value: AiFeedbackEvent[] }

export type RpcResponse =
  | { status: "ok"; data: RpcData }
  | { status: "error"; code: ErrorCode; message: string; details?: unknown }

export type RpcDataKind = RpcData["kind"]

export type RpcDataByKind<K extends RpcDataKind> = Extract<RpcData, { kind: K }>
