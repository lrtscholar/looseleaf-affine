# AFFiNE Local-First Feature Parity Matrix

This matrix defines the complete clean-room, 100% local-first feature parity target for **Looseleaf AFFiNE**. Every item is engineered from scratch in Rust + React/Looseleaf with zero cloud, account, billing, remote multiplayer, or remote AI dependencies.

Status legend:
- **Modeled (W1A)**: Exact domain structs, enum variants, and RPC contract implemented in `crates/la-model`.
- **Planned (W1B–W4)**: Scheduled for backend engine, frontend UI, or Tauri desktop waves.

---

## 1. Workspaces, Storage & Local Persistence

| Feature | Model / RPC Coverage | Target Crate(s) | Status |
| --- | --- | --- | --- |
| Multi-workspace management (create, switch, rename, icon, delete) | `Workspace`, `WorkspaceMeta`, `ListWorkspaces`..`DeleteWorkspace` | `la-storage`, `la-engine`, `apps/web` | Modeled (W1A) |
| SQLite WAL local database + schema migrations | Persistent store for workspaces, docs, databases, org, history | `la-storage` | Planned (W1B) |
| SHA-256 content-addressed binary blob store (images, attachments, covers) | `BlobMeta`, `BlobData`, `ListBlobs`, `DeleteBlob`, `/blobs` | `la-storage`, `la-server` | Modeled (W1A) |
| Workspace-wide custom document property definitions (Text, Number, Checkbox, Date, Tags) | `CustomPropertyDef`, `CustomPropertyType`, `CustomPropertyValue` | `la-model`, `la-storage`, `la-query` | Modeled (W1A) |
| Local undo/redo stack + deterministic CRDT op-log | `Undo`, `Redo`, `UndoRedoResult` | `la-crdt`, `la-engine` | Modeled (W1A) |
| Point-in-time local doc history snapshots & restore | `DocSnapshot`, `DocSnapshotMeta`, `CreateSnapshot`..`RestoreSnapshot` | `la-crdt`, `la-storage` | Modeled (W1A) |
| Full `.la-archive.zip` portable workspace backup & restore | `ExportWorkspaceZip`, `ImportWorkspaceZip` | `la-io`, `la-engine` | Modeled (W1A) |

---

## 2. Page Editor (Structured Block Document)

| Feature | Model / RPC Coverage | Target Crate(s) | Status |
| --- | --- | --- | --- |
| Dual-mode Page ↔ Edgeless switching per doc | `DocMode::Page` / `DocMode::Edgeless`, `DocMeta.primary_mode` | `la-model`, `apps/web` | Modeled (W1A) |
| Paragraph & Headings H1–H6 with collapsible toggles | `BlockKind::Paragraph`, `BlockKind::Heading { level, collapsed }` | `la-model`, `apps/web` | Modeled (W1A) |
| Bulleted, Numbered & Todo lists (nested + collapsible + checked) | `BulletedList`, `NumberedList`, `TodoList` | `la-model`, `apps/web` | Modeled (W1A) |
| Blockquotes & Callouts (icon + tone) | `Quote`, `Callout { icon, tone }` | `la-model`, `apps/web` | Modeled (W1A) |
| Code blocks (language, caption, line numbers, wrap, Code/Preview/Split for Mermaid/HTML/SVG) | `Code { language, caption, line_numbers, wrap, preview_mode }` | `la-model`, `apps/web` | Modeled (W1A) |
| Block LaTeX & inline LaTeX equations (offline KaTeX) | `BlockKind::Latex`, `TextMarks.inline_latex` | `la-model`, `apps/web` | Modeled (W1A) |
| Horizontal Divider | `BlockKind::Divider` | `la-model`, `apps/web` | Modeled (W1A) |
| Images (local blob, caption, width/height resize, rotation) | `BlockKind::Image` | `la-model`, `la-storage`, `apps/web` | Modeled (W1A) |
| File Attachments (local blob, filename, mime, size) | `BlockKind::Attachment` | `la-model`, `la-storage`, `apps/web` | Modeled (W1A) |
| Web Bookmarks & Web Embeds (Generic, YouTube, Vimeo, Figma, GitHub, Loom, Excalidraw, PDF) | `BlockKind::Bookmark`, `BlockKind::EmbedWeb` | `la-model`, `apps/web` | Modeled (W1A) |
| Simple Markdown-style tables (headers, rich-text cells, alignments) | `BlockKind::SimpleTable` | `la-model`, `apps/web` | Modeled (W1A) |
| Inline Database block | `BlockKind::Database { database_id }` | `la-model`, `la-query`, `apps/web` | Modeled (W1A) |
| Embedded Document & Synced Block references | `BlockKind::EmbedDoc { target_doc_id, style }` | `la-model`, `apps/web` | Modeled (W1A) |
| SurfaceRef (Page reference jumping to Edgeless frame/element) | `BlockKind::SurfaceRef { target_element_id, caption }` | `la-model`, `apps/web` | Modeled (W1A) |
| NoteContainer (Page ↔ Edgeless NoteCard bridge + paper stock) | `BlockKind::NoteContainer` | `la-model`, `apps/web` | Modeled (W1A) |
| Rich-text inline marks (bold, italic, underline, strike, code, color, highlight, link, `@doc`, `@date`, comment anchor) | `RichTextSpan`, `TextMarks` | `la-model`, `apps/web` | Modeled (W1A) |
| Drag-and-drop block reordering & nesting, slash menu (`/`), markdown shortcuts | `InsertBlock`, `UpdateBlock`, `MoveBlock`, `DeleteBlock`, `ReplaceDocBlocks` | `la-engine`, `apps/web` | Modeled (W1A) |
| Table of Contents outline, word/block counts, full-width toggle, cover image | `DocMeta`, `DocSummary` | `la-model`, `apps/web` | Modeled (W1A) |
| Local margin comments & threaded replies with resolve toggle | `LocalComment`, `CommentReply`, `AddComment`..`DeleteComment` | `la-model`, `la-engine`, `apps/web` | Modeled (W1A) |

---

## 3. Edgeless Mode (Infinite Canvas & Whiteboard)

| Feature | Model / RPC Coverage | Target Crate(s) | Status |
| --- | --- | --- | --- |
| Infinite pan/zoom viewport with DotGrid, Graph, Blank, or Desk background | `Viewport`, `EdgelessBackground`, `UpdateViewport` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Note Cards bridged to Page mode (paper stock, showInPage, collapse) | `ElementKind::NoteCard` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Sticky Notes (Yellow, Green, Orange, Pink, Blue; tactile tilt) | `ElementKind::StickyNote`, `StickyColor` | `la-model`, `apps/web` | Modeled (W1A) |
| Freeform Edgeless Text (rich spans, font family, size, color, alignment) | `ElementKind::EdgelessText` | `la-model`, `apps/web` | Modeled (W1A) |
| Shapes (Rect, RoundedRect, Ellipse, Diamond, Triangle) in Scribbled or General style | `ElementKind::Shape`, `ShapeType`, `ShapeStyle` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Smart Connectors (Straight, Orthogonal, Curve; element anchors & free points; arrowheads; labels; auto-routing) | `ElementKind::Connector`, `ConnectorEndpoint`, `PointStyle`, `RouteConnector` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Freehand Brush (Felt, Graphite, Marker with pressure points) & Highlighter | `ElementKind::Brush`, `ElementKind::Highlighter`, `PenKind` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Interactive Mindmaps (Right, Left, Balanced layouts; 4 styles; collapse/expand; auto-layout) | `ElementKind::Mindmap`, `MindmapNode`, `AutoLayoutMindmap` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Presentation Frames (Custom, 16:9, 4:3, A4, Letter, Square; slide order; slide navigator) | `ElementKind::Frame`, `FramePreset` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Groups, locking, opacity, rotation, z-ordering, alignment & distribution | `ElementKind::Group`, `AlignElements`, `ReorderElements`, `GroupElements`, `UngroupElement` | `la-model`, `la-canvas`, `apps/web` | Modeled (W1A) |
| Canvas Media Embeds (images, attachments, bookmarks on canvas) | `ElementKind::MediaEmbed` | `la-model`, `apps/web` | Modeled (W1A) |
| Vector SVG export of canvas or specific frame | `ExportCanvasSvg` | `la-canvas`, `la-engine` | Modeled (W1A) |

---

## 4. Structured Databases

| Feature | Model / RPC Coverage | Target Crate(s) | Status |
| --- | --- | --- | --- |
| 5 database views: Table, Kanban, Calendar, Gallery, List | `DbView`, `DbViewKind` | `la-model`, `la-query`, `apps/web` | Modeled (W1A) |
| 12 column types: Title, Text, Number (Plain/Percent/Currency), Select, MultiSelect, Checkbox, Date, Progress, Link, CreatedTime, UpdatedTime, Image | `DbColumn`, `DbColumnType`, `NumberFormat`, `SelectOption`, `DbCellValue` | `la-model`, `la-query`, `apps/web` | Modeled (W1A) |
| Multi-clause filters, multi-column sorting, and grouping | `DbFilter`, `DbSort`, `DbGroupBy`, `QueryDatabaseView`, `QueriedDatabaseView` | `la-query`, `la-engine` | Modeled (W1A) |
| Row ↔ Document linking (open any database row as a full dual-mode doc) | `DbRow.doc_id`, `AddDatabaseRow { create_doc }` | `la-model`, `la-engine` | Modeled (W1A) |

---

## 5. Organization, Discovery, Journals & Templates

| Feature | Model / RPC Coverage | Target Crate(s) | Status |
| --- | --- | --- | --- |
| Smart Collections with pinned `allowList`, AND/OR rules, group-by & order-by | `Collection`, `CollectionRule`, `GroupByParams`, `OrderByParams`, `EvaluateCollection` | `la-model`, `la-query`, `la-engine` | Modeled (W1A) |
| Complete AFFiNE FilterMethod set (all 11 date predicates/presets + 4 set ops + 4 equality/empty + 10 numeric/string ops) | `FilterMethod` (29 variants), `FilterValue`, `RuleField` | `la-model`, `la-query` | Modeled (W1A) |
| Nested Folders, color-coded Tags, and Favorites sidebar pinning | `FolderNode`, `Tag`, `FavoriteItem`, `FavoriteTarget` | `la-model`, `la-storage`, `apps/web` | Modeled (W1A) |
| Daily Journals with calendar month picker, week-start preference, and default journal template | `GetOrCreateJournal`, `ListJournalsByMonth`, `WorkspaceSettings.default_journal_template_id` | `la-engine`, `apps/web` | Modeled (W1A) |
| Document Templates & "Save as Template" | `DocMeta.is_template`, `CreateDoc { template_id }`, `SaveDocAsTemplate` | `la-engine`, `apps/web` | Modeled (W1A) |
| Trash bin (soft delete, restore, permanent delete, empty trash) | `TrashDoc`, `RestoreDoc`, `DeleteDocPermanently`, `EmptyTrash` | `la-engine`, `apps/web` | Modeled (W1A) |
| Bidirectional Link Graph & Backlinks panel | `LinkGraph`, `BacklinkItem`, `GetBacklinks`, `GetLinkGraph` | `la-storage`, `la-engine`, `apps/web` | Modeled (W1A) |
| Local SQLite FTS5 Full-Text Search & Cmd+K Quick Switcher | `SearchQuery`, `SearchHit`, `Search` | `la-search`, `la-engine`, `apps/web` | Modeled (W1A) |

---

## 6. Import, Export & Appearance

| Feature | Model / RPC Coverage | Target Crate(s) | Status |
| --- | --- | --- | --- |
| Document export: Markdown, HTML, JSON, SVG | `ExportDoc`, `ExportFormat`, `ExportedFile` | `la-io`, `la-canvas`, `la-engine` | Modeled (W1A) |
| Document import: Markdown, HTML, JSON | `ImportDoc`, `ImportFormat`, `ImportedDocResult` | `la-io`, `la-engine` | Modeled (W1A) |
| 4 Looseleaf themes (Light Desk, Dark Chalkboard, Forest, Zine) | `Theme` | `la-model`, `apps/web` | Modeled (W1A) |
| 19 Looseleaf Paper Stocks, 3 Density modes, Reduced Motion, 6 Font Voices | `PaperStock`, `Density`, `ReducedMotion`, `FontFamily` | `la-model`, `apps/web` | Modeled (W1A) |

---

## 7. Explicitly Excluded Cloud / Non-Local Features

The following AFFiNE cloud/SaaS features are **permanently out of scope** by design:

- User registration, login, OAuth, sessions, and workspace accounts
- Cloud workspace synchronization, WebSocket multiplayer cursors, and remote CRDT relays
- Billing, subscriptions, quotas, and license gating
- Public cloud publishing / share links
- Remote AI / LLM provider APIs and telemetry
