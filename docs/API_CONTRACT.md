# API Contract & Wire Format

This document is the canonical wire specification shared by:
- Rust core models: `crates/la-model/src/*.rs`
- Rust engine: `crates/la-engine`
- Local HTTP server: `crates/la-server` (default `http://127.0.0.1:4177`)
- Desktop shell: `src-tauri` (Tauri v2 IPC)
- Web frontend: `apps/web/src/api/types.ts` & `apps/web/src/api/client.ts`

---

## 1. Transports

### 1.1 Tauri v2 Desktop IPC (Auto-detected when `'__TAURI_INTERNALS__' in window`)

| Command | Arguments | Return Type |
| --- | --- | --- |
| `la_rpc` | `{ request: RpcRequest }` | `Promise<RpcResponse>` |
| `la_upload_blob` | `{ workspaceId: string, filename: string, mime: string, dataBase64: string }` | `Promise<BlobMeta>` |
| `la_get_blob_base64` | `{ workspaceId: string, hash: string }` | `Promise<BlobData>` |

### 1.2 Local Axum HTTP Server (`http://127.0.0.1:4177`, proxied by Vite at `/api` and `/blobs`)

| Endpoint | Method | Request | Response |
| --- | --- | --- | --- |
| `/api/health` | `GET` | — | `HealthInfo` JSON (`{ version, engine, localOnly }`) |
| `/api/rpc` | `POST` | `Content-Type: application/json`, body = `RpcRequest` | `200 OK` JSON `RpcResponse` (`status: "ok" \| "error"`) |
| `/blobs` | `POST` | `multipart/form-data` with fields `file` (binary) and `workspaceId` (text), OR raw bytes with headers `X-Workspace-Id`, `X-Filename`, `Content-Type` | `200 OK` JSON `BlobMeta` |
| `/blobs/:hash` | `GET` | Optional query `?workspaceId=<id>` | Raw binary bytes with `Content-Type`, `ETag`, `Cache-Control: public, max-age=31536000, immutable` |

---

## 2. Global JSON Serialization Rules

1. **Field naming**: Every struct field and struct-variant field uses `camelCase` (`#[serde(rename_all = "camelCase")]` / `rename_all_fields = "camelCase"`).
2. **Simple enums**: Every unit-only enum uses `camelCase` (`#[serde(rename_all = "camelCase")]`), **with one intentional exception**:
   - `PaperStock` uses `kebab-case` (`#[serde(rename_all = "kebab-case")]`) so wire values match Looseleaf's `<Paper stock="..." />` verbatim (`"paper"`, `"index-card"`, `"dot-grid"`, `"sticky-yellow"`, etc.).
3. **Timestamps**: RFC 3339 UTC ISO-8601 strings (`chrono::DateTime<Utc>`, e.g. `"2026-12-30T00:30:00Z"`).
4. **Calendar Dates**: ISO `YYYY-MM-DD` strings (e.g. `"2026-12-30"`).
5. **Identifiers**: UUID v4 strings (`WorkspaceId`, `DocId`, `BlockId`, `ElementId`, `DatabaseId`).
6. **`TextMarks` omission**: False boolean flags and `null` optional marks are omitted on serialization (`skip_serializing_if`) and default to `false` / `undefined` on deserialization.
7. **Tagged Unions**:
   - `RpcRequest`: adjacently tagged `{ "op": "<camelCase>", "params"?: { ... } }` (unit ops like `ping` and `listWorkspaces` omit `params`).
   - `RpcResponse`: internally tagged `{ "status": "ok", "data": RpcData }` | `{ "status": "error", "code": ErrorCode, "message": string, "details"?: unknown }`.
   - `RpcData`: adjacently tagged `{ "kind": "<camelCase>", "value"?: ... }` (`ack` omits `value`).
   - `BlockKind`: internally tagged `{ "type": "<camelCase>", ...fields }`.
   - `ElementKind`: internally tagged `{ "type": "<camelCase>", ...fields }`.
   - `ConnectorEndpoint`: internally tagged `{ "kind": "element" | "point", ...fields }`.
   - `CustomPropertyValue`: adjacently tagged `{ "type": "<camelCase>", "value": ... }`.
   - `NumberFormat`: adjacently tagged `{ "type": "plain" | "percent" }` or `{ "type": "currency", "code": "USD" }`.
   - `DbColumnType`: internally tagged `{ "type": "<camelCase>", ...fields }`.
   - `DbCellValue`: adjacently tagged `{ "type": "<camelCase>", "value"?: ... }` (`empty` omits `value`).
   - `FilterValue`: adjacently tagged `{ "type": "<camelCase>", "value": ... }`.
   - `RuleField`: internally tagged `{ "kind": "<camelCase>", ...fields }`.
   - `FavoriteTarget`: internally tagged `{ "kind": "doc" | "collection" | "folder" | "tag", ...fields }`.

---

## 3. Domain Model Reference (TypeScript Equivalents)

### 3.1 Workspace & Appearance (`workspace.rs`)

```ts
export type WorkspaceId = string;
export type DocId = string;
export type BlockId = string;
export type ElementId = string;
export type DatabaseId = string;
export type IsoDateTime = string; // RFC 3339 UTC
export type IsoDate = string;     // YYYY-MM-DD

export type Theme = 'lightDesk' | 'darkChalkboard' | 'forest' | 'zine';

export type PaperStock =
  | 'paper' | 'card' | 'slip' | 'index-card' | 'graph' | 'dot-grid'
  | 'check' | 'ledger' | 'pad' | 'kraft' | 'napkin'
  | 'sticky-yellow' | 'sticky-green' | 'sticky-orange' | 'sticky-pink' | 'sticky-blue'
  | 'photo' | 'parchment' | 'receipt';

export type Density = 'comfortable' | 'compact' | 'calm';
export type ReducedMotion = 'system' | 'reduce' | 'full';
export type FontFamily = 'hand' | 'script' | 'type' | 'mono' | 'sans' | 'serif';
export type DefaultDocMode = 'page' | 'edgeless' | 'ask';
export type EdgelessBackground = 'dotGrid' | 'graph' | 'blank' | 'desk';

export interface WorkspaceMeta {
  name: string;
  icon: string | null;
  description: string;
  avatarBlobHash: string | null;
}

export interface WorkspaceSettings {
  theme: Theme;
  paperStock: PaperStock;
  density: Density;
  reducedMotion: ReducedMotion;
  fontFamily: FontFamily;
  fontSize: number;
  defaultDocMode: DefaultDocMode;
  fullWidthDefault: boolean;
  displayDocInfo: boolean;
  displayBacklinks: boolean;
  codeLineNumbers: boolean;
  autoTitleWithDate: boolean;
  dateTitleFormat: string;
  defaultDocTemplateId: DocId | null;
  defaultJournalTemplateId: DocId | null;
  calendarFirstDayOfWeek: number; // 0=Sun..6=Sat
  edgelessBackground: EdgelessBackground;
  spellcheck: boolean;
  autoSnapshotIntervalMins: number;
}

export interface Workspace {
  id: WorkspaceId;
  meta: WorkspaceMeta;
  settings: WorkspaceSettings;
  customProperties: CustomPropertyDef[];
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}
```

### 3.2 Documents, Custom Properties, Comments, Snapshots & Blobs (`doc.rs`)

```ts
export type DocMode = 'page' | 'edgeless';
export type CustomPropertyType = 'text' | 'number' | 'checkbox' | 'date' | 'tags';

export interface CustomPropertyDef {
  id: string;
  name: string;
  propertyType: CustomPropertyType;
  icon: string | null;
  order: number;
}

export type CustomPropertyValue =
  | { type: 'text'; value: string }
  | { type: 'number'; value: number }
  | { type: 'checkbox'; value: boolean }
  | { type: 'date'; value: string }
  | { type: 'tags'; value: string[] };

export interface CommentReply {
  id: string;
  author: string;
  body: string;
  createdAt: IsoDateTime;
}

export interface LocalComment {
  id: string;
  docId: DocId;
  blockId: BlockId | null;
  anchorQuote: string | null;
  author: string;
  body: string;
  resolved: boolean;
  replies: CommentReply[];
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export interface DocMeta {
  title: string;
  icon: string | null;
  coverBlobHash: string | null;
  primaryMode: DocMode;
  paperStock: PaperStock | null;
  fullWidth: boolean | null;
  tags: string[];
  folderId: string | null;
  favorite: boolean;
  isTemplate: boolean;
  isJournal: boolean;
  journalDate: IsoDate | null;
  trashed: boolean;
  trashedAt: IsoDateTime | null;
  properties: Record<string, CustomPropertyValue>;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export interface Doc {
  id: DocId;
  workspaceId: WorkspaceId;
  meta: DocMeta;
  rootBlockIds: BlockId[];
  blocks: Record<BlockId, Block>;
  elements: Record<ElementId, EdgelessElement>;
  viewport: Viewport;
  comments: LocalComment[];
  revision: number;
}

export interface DocSummary {
  id: DocId;
  workspaceId: WorkspaceId;
  title: string;
  icon: string | null;
  primaryMode: DocMode;
  tags: string[];
  folderId: string | null;
  favorite: boolean;
  isTemplate: boolean;
  isJournal: boolean;
  journalDate: IsoDate | null;
  trashed: boolean;
  trashedAt: IsoDateTime | null;
  excerpt: string;
  wordCount: number;
  blockCount: number;
  elementCount: number;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export interface DocSnapshotMeta {
  id: string;
  docId: DocId;
  workspaceId: WorkspaceId;
  label: string | null;
  revision: number;
  createdAt: IsoDateTime;
}

export interface DocSnapshot {
  meta: DocSnapshotMeta;
  doc: Doc;
}

export interface BlobMeta {
  hash: string;
  workspaceId: WorkspaceId;
  filename: string;
  mime: string;
  sizeBytes: number;
  createdAt: IsoDateTime;
}

export interface BlobData {
  meta: BlobMeta;
  dataBase64: string;
}
```

### 3.3 Blocks & Rich Text (`block.rs`)

```ts
export type TextAlign = 'left' | 'center' | 'right';
export type CodePreviewMode = 'code' | 'preview' | 'split';
export type EmbedDocStyle = 'card' | 'syncedBlock' | 'link';
export type WebEmbedProvider =
  | 'generic' | 'youtube' | 'vimeo' | 'figma' | 'github' | 'loom' | 'excalidraw' | 'pdf';

export interface TextMarks {
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  code?: boolean;
  color?: string;
  highlight?: string;
  link?: string;
  inlineLatex?: string;
  docRef?: DocId;
  dateRef?: IsoDate;
  commentId?: string;
}

export interface RichTextSpan {
  text: string;
  marks: TextMarks;
}

export type BlockKind =
  | { type: 'paragraph' }
  | { type: 'heading'; level: number; collapsed: boolean }
  | { type: 'bulletedList'; collapsed: boolean }
  | { type: 'numberedList'; collapsed: boolean }
  | { type: 'todoList'; checked: boolean; collapsed: boolean }
  | { type: 'quote' }
  | { type: 'callout'; icon: string; tone: string }
  | { type: 'code'; language: string; caption: string; lineNumbers: boolean; wrap: boolean; previewMode: CodePreviewMode }
  | { type: 'latex'; equation: string }
  | { type: 'divider' }
  | { type: 'image'; blobHash: string; caption: string; width: number | null; height: number | null; rotation: number }
  | { type: 'attachment'; blobHash: string; filename: string; mime: string; sizeBytes: number }
  | { type: 'bookmark'; url: string; title: string; description: string; iconUrl: string | null }
  | { type: 'simpleTable'; headers: boolean; rows: RichTextSpan[][][]; alignments: TextAlign[] }
  | { type: 'database'; databaseId: DatabaseId }
  | { type: 'embedDoc'; targetDocId: DocId; style: EmbedDocStyle }
  | { type: 'surfaceRef'; targetElementId: ElementId; caption: string }
  | { type: 'embedWeb'; url: string; provider: WebEmbedProvider; title: string }
  | { type: 'noteContainer'; title: string | null; paperStock: PaperStock | null; showInPage: boolean };

export interface Block {
  id: BlockId;
  parentId: BlockId | null;
  kind: BlockKind;
  content: RichTextSpan[];
  children: BlockId[];
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}
```

### 3.4 Edgeless Canvas (`canvas.rs`)

```ts
export interface XYWH { x: number; y: number; w: number; h: number }
export interface Viewport { x: number; y: number; zoom: number }

export type StickyColor = 'yellow' | 'green' | 'orange' | 'pink' | 'blue';
export type ShapeType = 'rect' | 'roundedRect' | 'ellipse' | 'diamond' | 'triangle';
export type ShapeStyle = 'scribbled' | 'general';
export type ConnectorMode = 'straight' | 'orthogonal' | 'curve';
export type PointStyle = 'none' | 'arrow' | 'triangle' | 'circle' | 'diamond';
export type PenKind = 'felt' | 'graphite' | 'marker';
export type MindmapLayout = 'right' | 'left' | 'balanced';
export type MindmapStyle = 'one' | 'two' | 'three' | 'four';
export type FramePreset =
  | 'custom' | 'presentation16x9' | 'presentation4x3' | 'a4Portrait' | 'a4Landscape' | 'letter' | 'square';
export type CanvasAlignment =
  | 'left' | 'centerH' | 'right' | 'top' | 'centerV' | 'bottom' | 'distributeH' | 'distributeV';
export type ZOrderAction = 'bringToFront' | 'bringForward' | 'sendBackward' | 'sendToBack';

export type ConnectorEndpoint =
  | { kind: 'element'; elementId: ElementId; anchor: [number, number] }
  | { kind: 'point'; x: number; y: number };

export interface MindmapNode {
  id: string;
  text: string;
  collapsed: boolean;
  color: string | null;
  children: MindmapNode[];
}

export type ElementKind =
  | { type: 'noteCard'; blockId: BlockId; stock: PaperStock; showInPage: boolean; collapsed: boolean }
  | { type: 'stickyNote'; text: string; color: StickyColor; tilted: boolean }
  | { type: 'edgelessText'; spans: RichTextSpan[]; fontSize: number; fontFamily: FontFamily; color: string; align: TextAlign }
  | { type: 'shape'; shapeType: ShapeType; style: ShapeStyle; fill: string | null; stroke: string; strokeWidth: number; dashed: boolean; text: string; fontSize: number; radius: number }
  | { type: 'connector'; mode: ConnectorMode; source: ConnectorEndpoint; target: ConnectorEndpoint; frontStyle: PointStyle; rearStyle: PointStyle; stroke: string; strokeWidth: number; dashed: boolean; label: string | null; waypoints: [number, number][] }
  | { type: 'brush'; points: [number, number, number][]; color: string; strokeWidth: number; penKind: PenKind }
  | { type: 'highlighter'; points: [number, number, number][]; color: string; strokeWidth: number }
  | { type: 'mindmap'; layout: MindmapLayout; style: MindmapStyle; root: MindmapNode }
  | { type: 'frame'; title: string; background: string | null; preset: FramePreset; order: number }
  | { type: 'group'; title: string; childIds: ElementId[] }
  | { type: 'mediaEmbed'; blockId: BlockId };

export interface EdgelessElement {
  id: ElementId;
  xywh: XYWH;
  rotate: number;
  zIndex: number;
  locked: boolean;
  opacity: number;
  groupId: ElementId | null;
  frameId: ElementId | null;
  kind: ElementKind;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}
```

### 3.5 Databases (`database.rs`)

```ts
export type NumberFormat =
  | { type: 'plain' }
  | { type: 'percent' }
  | { type: 'currency'; code: string };

export interface SelectOption { id: string; label: string; color: string }

export type DbColumnType =
  | { type: 'title' }
  | { type: 'text' }
  | { type: 'number'; format: NumberFormat }
  | { type: 'select'; options: SelectOption[] }
  | { type: 'multiSelect'; options: SelectOption[] }
  | { type: 'checkbox' }
  | { type: 'date' }
  | { type: 'progress' }
  | { type: 'link' }
  | { type: 'createdTime' }
  | { type: 'updatedTime' }
  | { type: 'image' };

export interface DbColumn {
  id: string;
  name: string;
  columnType: DbColumnType;
  width: number;
}

export type DbCellValue =
  | { type: 'empty' }
  | { type: 'text'; value: string }
  | { type: 'richText'; value: RichTextSpan[] }
  | { type: 'number'; value: number }
  | { type: 'select'; value: string | null }
  | { type: 'multiSelect'; value: string[] }
  | { type: 'checkbox'; value: boolean }
  | { type: 'date'; value: { start: string; end: string | null; includeTime: boolean } }
  | { type: 'progress'; value: number }
  | { type: 'link'; value: { url: string; title: string | null } }
  | { type: 'timestamp'; value: IsoDateTime }
  | { type: 'image'; value: { blobHash: string; alt: string } };

export interface DbRow {
  id: string;
  docId: DocId | null;
  cells: Record<string, DbCellValue>;
  order: number;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export type DbViewKind = 'table' | 'kanban' | 'calendar' | 'gallery' | 'list';

export interface DbFilter { columnId: string; method: FilterMethod; value: FilterValue | null }
export interface DbSort { columnId: string; direction: SortDirection }
export interface DbGroupBy { columnId: string; direction: SortDirection; hideEmpty: boolean }

export interface DbView {
  id: string;
  name: string;
  kind: DbViewKind;
  filters: DbFilter[];
  sorts: DbSort[];
  groupBy: DbGroupBy | null;
  hiddenColumnIds: string[];
  columnWidths: Record<string, number>;
  dateColumnId: string | null;
  coverColumnId: string | null;
}

export interface DatabaseModel {
  id: DatabaseId;
  workspaceId: WorkspaceId;
  docId: DocId;
  title: string;
  columns: DbColumn[];
  rows: DbRow[];
  views: DbView[];
  activeViewId: string;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export interface DatabaseRowGroup { key: string; label: string; rows: DbRow[] }
export interface QueriedDatabaseView {
  databaseId: DatabaseId;
  viewId: string;
  groups: DatabaseRowGroup[];
  totalRows: number;
}
```

### 3.6 Organization, Link Graph & Search (`organize.rs`)

```ts
export type FilterMethod =
  | 'after' | 'before' | 'between'
  | 'last3Days' | 'last7Days' | 'last15Days' | 'last30Days'
  | 'thisWeek' | 'thisMonth' | 'thisQuarter' | 'thisYear'
  | 'includeAll' | 'includeAnyOf' | 'notIncludeAll' | 'notIncludeAnyOf'
  | 'is' | 'isNot' | 'isEmpty' | 'isNotEmpty'
  | 'eq' | 'neq' | 'gt' | 'lt' | 'gte' | 'lte'
  | 'contains' | 'notContains' | 'startsWith' | 'endsWith';

export type FilterValue =
  | { type: 'string'; value: string }
  | { type: 'strings'; value: string[] }
  | { type: 'number'; value: number }
  | { type: 'bool'; value: boolean }
  | { type: 'date'; value: string }
  | { type: 'dateRange'; value: { start: string; end: string } };

export type RuleField =
  | { kind: 'title' }
  | { kind: 'tags' }
  | { kind: 'primaryMode' }
  | { kind: 'createdAt' }
  | { kind: 'updatedAt' }
  | { kind: 'favorite' }
  | { kind: 'folderId' }
  | { kind: 'isJournal' }
  | { kind: 'journalDate' }
  | { kind: 'hasBacklinks' }
  | { kind: 'customProperty'; propertyId: string };

export type SortDirection = 'asc' | 'desc';

export interface CollectionRule { field: RuleField; method: FilterMethod; value: FilterValue | null }
export interface GroupByParams { field: RuleField; direction: SortDirection }
export interface OrderByParams { field: RuleField; direction: SortDirection }

export interface Collection {
  id: string;
  workspaceId: WorkspaceId;
  name: string;
  icon: string | null;
  allowList: DocId[];
  rules: CollectionRule[];
  matchAll: boolean;
  groupBy: GroupByParams | null;
  orderBy: OrderByParams | null;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export interface DocGroup { key: string; label: string; docs: DocSummary[] }
export interface EvaluatedCollection { collectionId: string; groups: DocGroup[]; totalDocs: number }

export interface Tag { id: string; workspaceId: WorkspaceId; name: string; color: string; createdAt: IsoDateTime }
export interface FolderNode {
  id: string;
  workspaceId: WorkspaceId;
  parentId: string | null;
  name: string;
  icon: string | null;
  order: number;
  createdAt: IsoDateTime;
  updatedAt: IsoDateTime;
}

export type FavoriteTarget =
  | { kind: 'doc'; docId: DocId }
  | { kind: 'collection'; collectionId: string }
  | { kind: 'folder'; folderId: string }
  | { kind: 'tag'; tagId: string };

export interface FavoriteItem {
  id: string;
  workspaceId: WorkspaceId;
  target: FavoriteTarget;
  order: number;
  createdAt: IsoDateTime;
}

export type LinkEdgeKind = 'docRef' | 'embedDoc';

export interface LinkGraphNode {
  docId: DocId;
  title: string;
  icon: string | null;
  primaryMode: DocMode;
  tags: string[];
  isJournal: boolean;
  inDegree: number;
  outDegree: number;
}

export interface LinkGraphEdge {
  sourceDocId: DocId;
  targetDocId: DocId;
  blockId: BlockId | null;
  kind: LinkEdgeKind;
}

export interface LinkGraph { nodes: LinkGraphNode[]; edges: LinkGraphEdge[] }

export interface BacklinkItem {
  sourceDocId: DocId;
  sourceTitle: string;
  sourceIcon: string | null;
  blockId: BlockId | null;
  snippet: string;
  kind: LinkEdgeKind;
}

export interface SearchQuery {
  query: string;
  tagIds?: string[];
  mode?: DocMode | null;
  includeTrashed?: boolean;
  limit?: number | null;
  offset?: number | null;
}

export interface SearchHit {
  docId: DocId;
  title: string;
  icon: string | null;
  primaryMode: DocMode;
  blockId: BlockId | null;
  elementId: ElementId | null;
  snippet: string;
  score: number;
  updatedAt: IsoDateTime;
}
```

---

## 4. Complete RPC Operation Table (`rpc.rs`)

### 4.1 Response Envelope

```ts
export type ErrorCode =
  | 'invalidRequest'
  | 'notFound'
  | 'conflict'
  | 'validationFailed'
  | 'storageError'
  | 'ioError'
  | 'internalError';

export type RpcResponse =
  | { status: 'ok'; data: RpcData }
  | { status: 'error'; code: ErrorCode; message: string; details?: unknown };
```

### 4.2 `RpcData` Variants

| `kind` | `value` Type |
| --- | --- |
| `ack` | *(omitted)* |
| `health` | `HealthInfo` (`{ version, engine, localOnly }`) |
| `workspace` | `Workspace` |
| `workspaces` | `Workspace[]` |
| `doc` | `Doc` |
| `docs` | `DocSummary[]` |
| `block` | `Block` |
| `element` | `EdgelessElement` |
| `elements` | `EdgelessElement[]` |
| `viewport` | `Viewport` |
| `undoRedo` | `UndoRedoResult` (`{ doc, applied, canUndo, canRedo }`) |
| `snapshotMeta` | `DocSnapshotMeta` |
| `snapshotMetas` | `DocSnapshotMeta[]` |
| `snapshot` | `DocSnapshot` |
| `comment` | `LocalComment` |
| `database` | `DatabaseModel` |
| `queriedDatabaseView` | `QueriedDatabaseView` |
| `collection` | `Collection` |
| `collections` | `Collection[]` |
| `evaluatedCollection` | `EvaluatedCollection` |
| `tag` | `Tag` |
| `tags` | `Tag[]` |
| `folder` | `FolderNode` |
| `folders` | `FolderNode[]` |
| `favorite` | `FavoriteItem` |
| `favorites` | `FavoriteItem[]` |
| `searchHits` | `SearchHit[]` |
| `backlinks` | `BacklinkItem[]` |
| `linkGraph` | `LinkGraph` |
| `blobs` | `BlobMeta[]` |
| `exportedFile` | `ExportedFile` (`{ filename, mime, contentUtf8?, contentBase64? }`) |
| `importedDoc` | `ImportedDocResult` (`{ doc, warnings }`) |
| `exportedWorkspaceZip` | `ExportedWorkspaceZip` (`{ filename, sizeBytes, archiveBase64 }`) |
| `importedWorkspace` | `ImportedWorkspaceResult` (`{ workspace, docCount, databaseCount, blobCount, warnings }`) |
| `count` | `number` |
| `aiStatus` | `AiStatus` |
| `aiConfig` | `AiConfig` |
| `detectedProviders` | `DetectedProvider[]` |
| `reindexStats` | `ReindexStats` |
| `ragAnswer` | `RagAnswer` |
| `agentExecutionResult` | `AgentExecutionResult` |
| `marginReviewResult` | `MarginReviewResult` |
| `databaseVerificationResult` | `DatabaseVerificationResult` |
| `aiFeedbackEvent` | `AiFeedbackEvent` |
| `aiFeedbackList` | `AiFeedbackEvent[]` |

### 4.3 `RpcRequest` Operations (`{ "op": "...", "params"?: { ... } }`)

| `op` | `params` Shape | `RpcData.kind` Returned |
| --- | --- | --- |
| `ping` | *(omitted)* | `health` |
| `listWorkspaces` | *(omitted)* | `workspaces` |
| `createWorkspace` | `{ name, icon?, description? }` | `workspace` |
| `getWorkspace` | `{ workspaceId }` | `workspace` |
| `updateWorkspaceMeta` | `{ workspaceId, meta }` | `workspace` |
| `updateWorkspaceSettings` | `{ workspaceId, settings }` | `workspace` |
| `deleteWorkspace` | `{ workspaceId }` | `ack` |
| `upsertCustomPropertyDef` | `{ workspaceId, def }` | `workspace` |
| `deleteCustomPropertyDef` | `{ workspaceId, propertyId }` | `workspace` |
| `listDocs` | `{ workspaceId, includeTrashed?, folderId?, tagId?, templatesOnly?, journalsOnly? }` | `docs` |
| `createDoc` | `{ workspaceId, title?, mode?, folderId?, templateId?, tags?, isTemplate? }` | `doc` |
| `getDoc` | `{ workspaceId, docId }` | `doc` |
| `updateDocMeta` | `{ workspaceId, docId, meta }` | `doc` |
| `duplicateDoc` | `{ workspaceId, docId }` | `doc` |
| `trashDoc` | `{ workspaceId, docId }` | `doc` |
| `restoreDoc` | `{ workspaceId, docId }` | `doc` |
| `deleteDocPermanently` | `{ workspaceId, docId }` | `ack` |
| `emptyTrash` | `{ workspaceId }` | `count` |
| `getOrCreateJournal` | `{ workspaceId, date }` | `doc` |
| `listJournalsByMonth` | `{ workspaceId, year, month }` | `docs` |
| `saveDocAsTemplate` | `{ workspaceId, docId, title? }` | `doc` |
| `insertBlock` | `{ workspaceId, docId, parentId?, afterBlockId?, kind, content? }` | `block` |
| `updateBlock` | `{ workspaceId, docId, blockId, kind?, content? }` | `block` |
| `moveBlock` | `{ workspaceId, docId, blockId, newParentId?, index }` | `doc` |
| `deleteBlock` | `{ workspaceId, docId, blockId }` | `doc` |
| `replaceDocBlocks` | `{ workspaceId, docId, rootBlockIds, blocks }` | `doc` |
| `upsertElement` | `{ workspaceId, docId, element }` | `element` |
| `batchUpsertElements` | `{ workspaceId, docId, elements }` | `elements` |
| `deleteElements` | `{ workspaceId, docId, elementIds }` | `count` |
| `updateViewport` | `{ workspaceId, docId, viewport }` | `viewport` |
| `alignElements` | `{ workspaceId, docId, elementIds, alignment }` | `elements` |
| `reorderElements` | `{ workspaceId, docId, elementIds, action }` | `elements` |
| `groupElements` | `{ workspaceId, docId, elementIds, title? }` | `element` |
| `ungroupElement` | `{ workspaceId, docId, groupId }` | `elements` |
| `autoLayoutMindmap` | `{ workspaceId, docId, elementId }` | `element` |
| `routeConnector` | `{ workspaceId, docId, elementId }` | `element` |
| `exportCanvasSvg` | `{ workspaceId, docId, frameId? }` | `exportedFile` |
| `undo` | `{ workspaceId, docId }` | `undoRedo` |
| `redo` | `{ workspaceId, docId }` | `undoRedo` |
| `createSnapshot` | `{ workspaceId, docId, label? }` | `snapshotMeta` |
| `listSnapshots` | `{ workspaceId, docId }` | `snapshotMetas` |
| `getSnapshot` | `{ workspaceId, snapshotId }` | `snapshot` |
| `restoreSnapshot` | `{ workspaceId, docId, snapshotId }` | `doc` |
| `addComment` | `{ workspaceId, docId, blockId?, anchorQuote?, author, body }` | `comment` |
| `replyComment` | `{ workspaceId, docId, commentId, author, body }` | `comment` |
| `resolveComment` | `{ workspaceId, docId, commentId, resolved }` | `comment` |
| `deleteComment` | `{ workspaceId, docId, commentId }` | `ack` |
| `createDatabase` | `{ workspaceId, docId, title }` | `database` |
| `getDatabase` | `{ workspaceId, databaseId }` | `database` |
| `updateDatabase` | `{ workspaceId, database }` | `database` |
| `deleteDatabase` | `{ workspaceId, databaseId }` | `ack` |
| `addDatabaseColumn` | `{ workspaceId, databaseId, column }` | `database` |
| `updateDatabaseColumn` | `{ workspaceId, databaseId, column }` | `database` |
| `deleteDatabaseColumn` | `{ workspaceId, databaseId, columnId }` | `database` |
| `addDatabaseRow` | `{ workspaceId, databaseId, cells?, createDoc? }` | `database` |
| `updateDatabaseCell` | `{ workspaceId, databaseId, rowId, columnId, value }` | `database` |
| `reorderDatabaseRow` | `{ workspaceId, databaseId, rowId, newOrder }` | `database` |
| `deleteDatabaseRow` | `{ workspaceId, databaseId, rowId }` | `database` |
| `upsertDatabaseView` | `{ workspaceId, databaseId, view }` | `database` |
| `deleteDatabaseView` | `{ workspaceId, databaseId, viewId }` | `database` |
| `queryDatabaseView` | `{ workspaceId, databaseId, viewId }` | `queriedDatabaseView` |
| `listCollections` | `{ workspaceId }` | `collections` |
| `upsertCollection` | `{ workspaceId, collection }` | `collection` |
| `deleteCollection` | `{ workspaceId, collectionId }` | `ack` |
| `evaluateCollection` | `{ workspaceId, collectionId }` | `evaluatedCollection` |
| `listTags` | `{ workspaceId }` | `tags` |
| `upsertTag` | `{ workspaceId, tag }` | `tag` |
| `deleteTag` | `{ workspaceId, tagId }` | `ack` |
| `listFolders` | `{ workspaceId }` | `folders` |
| `upsertFolder` | `{ workspaceId, folder }` | `folder` |
| `deleteFolder` | `{ workspaceId, folderId }` | `ack` |
| `listFavorites` | `{ workspaceId }` | `favorites` |
| `upsertFavorite` | `{ workspaceId, item }` | `favorite` |
| `deleteFavorite` | `{ workspaceId, favoriteId }` | `ack` |
| `search` | `{ workspaceId, query }` | `searchHits` |
| `getBacklinks` | `{ workspaceId, docId }` | `backlinks` |
| `getLinkGraph` | `{ workspaceId }` | `linkGraph` |
| `listBlobs` | `{ workspaceId }` | `blobs` |
| `deleteBlob` | `{ workspaceId, hash }` | `ack` |
| `exportDoc` | `{ workspaceId, docId, format }` (`format`: `'markdown' \| 'html' \| 'json' \| 'svg'`) | `exportedFile` |
| `importDoc` | `{ workspaceId, format, filename, content, folderId? }` (`format`: `'markdown' \| 'html' \| 'json'`) | `importedDoc` |
| `exportWorkspaceZip` | `{ workspaceId }` | `exportedWorkspaceZip` |
| `importWorkspaceZip` | `{ archiveBase64, workspaceName? }` | `importedWorkspace` |
| `getAiStatus` | `{ workspaceId }` | `aiStatus` |
| `updateAiConfig` | `{ workspaceId, config }` | `aiConfig` |
| `discoverLocalProviders` | `{}` | `detectedProviders` |
| `reindexEmbeddings` | `{ workspaceId }` | `reindexStats` |
| `hybridRagQuery` | `{ workspaceId, query, scopeDocId?, limit? }` | `ragAnswer` |
| `runAgentAction` | `{ workspaceId, docId?, prompt, actionHint?, confirmed? }` | `agentExecutionResult` |
| `runMarginReview` | `{ workspaceId, docId }` | `marginReviewResult` |
| `verifyDatabase` | `{ workspaceId, databaseId }` | `databaseVerificationResult` |
| `submitAiFeedback` | `{ workspaceId, interactionId, rating, reasonTag?, note?, prompt, outputSummary }` | `aiFeedbackEvent` |
| `listAiFeedback` | `{ workspaceId, limit? }` | `aiFeedbackList` |

### 4.4 Local AI, Hybrid GraphRAG, Agent & Feedback Types (`ai.rs`)

- `AiProviderKind`: `'auto' | 'localBuiltin' | 'openaiCompat'`
- `AiConfig`: `{ providerKind, endpointUrl, modelName, embedModelName, temperature, maxRagChunks, enableLinkGraphBoost, enableFeedbackMemory }`
- `HardwareProfile`: `{ os, arch, cpuCores, totalRamGb, recommendedTier, recommendedLlm, recommendedEmbedder, recommendedReranker }`
- `DetectedProvider`: `{ id, name, kind, endpointUrl, available, models, latencyMs? }`
- `AiStatus`: `{ hardwareProfile, providers, activeConfig, indexedChunks, indexedVectors, feedbackCount, mcpCommand }`
- `ReindexStats`: `{ docsIndexed, chunksIndexed, vectorsStored, dims }` (`dims = 256`)
- `HybridHit`: `{ chunkId, docId, docTitle, blockId?, sourceKind, snippet, ftsRank?, vecScore?, graphBoost?, rrfScore, rerankScore }`
- `RagCitation`: `{ index, docId, docTitle, blockId?, snippet, score, sourceKind }`
- `RagAnswer`: `{ interactionId, answerMarkdown, citations, retrievalHits, providerUsed, modelUsed, latencyMs, grounded }`
- `AgentActionHint`: `'auto' | 'outlineToMindmap' | 'outlineToSlides' | 'stickiesToKanban' | 'stickiesToFrames' | 'nlToCollection' | 'autoTagAndLink' | 'verifyDatabase' | 'marginReview'`
- `AgentExecutionStatus`: `'executed' | 'needsConfirmation'`
- `AgentChangeItem`: `{ kind, targetId, docId?, label, detail }`
- `FollowUpChip`: `{ label, prompt, actionHint }`
- `VerificationSeverity`: `'info' | 'warning' | 'error'`
- `VerificationWarning`: `{ id, severity, targetId, field?, message, suggestedFix? }`
- `AgentExecutionResult`: `{ interactionId, status, summary, confirmationReason?, plannedActions, changes, verificationWarnings, followUpChips, undoDocIds, providerUsed, latencyMs }`
- `MarginReviewResult`: `{ interactionId, commentsCreated, warnings, summary }`
- `DatabaseVerificationResult`: `{ checkedRows, warnings, summary }`
- `FeedbackRating`: `'up' | 'down'`
- `AiFeedbackEvent`: `{ id, workspaceId, interactionId, rating, reasonTag?, note?, prompt, outputSummary, createdAt }`

---

## 5. Wire Examples

### Request Example (HTTP `POST /api/rpc` or Tauri `invoke('la_rpc', { request })`)

```json
{
  "op": "insertBlock",
  "params": {
    "workspaceId": "ws-01",
    "docId": "doc-01",
    "parentId": null,
    "afterBlockId": null,
    "kind": {
      "type": "heading",
      "level": 2,
      "collapsed": false
    },
    "content": [
      {
        "text": "Quarterly Architecture Notes",
        "marks": { "bold": true }
      }
    ]
  }
}
```

### Success Response Example

```json
{
  "status": "ok",
  "data": {
    "kind": "block",
    "value": {
      "id": "blk-01",
      "parentId": null,
      "kind": { "type": "heading", "level": 2, "collapsed": false },
      "content": [{ "text": "Quarterly Architecture Notes", "marks": { "bold": true } }],
      "children": [],
      "createdAt": "2026-12-30T00:00:00Z",
      "updatedAt": "2026-12-30T00:00:00Z"
    }
  }
}
```

### Error Response Example

```json
{
  "status": "error",
  "code": "notFound",
  "message": "document doc-99 not found"
}
```
