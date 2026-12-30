# AFFiNE Local-First Feature Parity Matrix

This matrix records the complete clean-room, 100% local-first feature parity of **Looseleaf AFFiNE**. Every item is engineered from scratch in Rust + React/Looseleaf with zero cloud, account, billing, remote multiplayer, or remote AI dependencies.

## Verification Evidence Summary

| Layer | Coverage | Evidence |
| --- | --- | --- |
| **Rust Core Workspace (`crates/*`)** | **149 passing tests**, 0 warnings (`cargo clippy --workspace --all-targets -- -D warnings`) | `la-model` (7), `la-crdt` (25), `la-storage` (8), `la-search` (7), `la-query` (11), `la-canvas` (26), `la-io` (11), `la-engine` (49), `la-server` (5) |
| **Tauri v2 Native Shell (`src-tauri`)** | **4 passing tests**, 0 warnings (`cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`) | Embedded `la-engine` IPC (`la_rpc`, `la_upload_blob`, `la_get_blob_base64`, `la_health`) + `#[cfg(desktop)]` native application menu |
| **Web Frontend & Playwright E2E (`apps/web`)** | **7/7 Playwright E2E specs**, **14/14 visual verification screenshots**, `tsc --noEmit` + Vite production bundle | `01-workspace-views`, `02-page-editor`, `03-database`, `04-edgeless-whiteboard`, `05-search-io-themes`, `06-mobile-android`, `07-screenshots` (zero `pageerror`, zero `console.error`, zero external requests, zero missing icons) |
| **Linux Desktop Packaging** | Native release binary built locally | `cargo build --release --manifest-path src-tauri/Cargo.toml` -> `src-tauri/target/release/looseleaf-affine` |
| **Android Native APK (`com.looseleaf.affine`)** | Universal debug APK built locally (`aarch64` + `x86_64`) and verified via `apkanalyzer` & `unzip -l` | Bundles `lib/arm64-v8a/liblooseleaf_affine_lib.so` & `lib/x86_64/liblooseleaf_affine_lib.so` with `tauri-codegen` embedded `/index.html`, `/fonts/KevinSans-Regular.woff2`, `/fonts/KevinSans-Bold.woff2`, `adjustResize` IME mode, and `usesCleartextTraffic="false"` |
| **Multi-Platform GitHub Actions CI** | 4 automated jobs in `.github/workflows/ci.yml` | `rust-and-web-e2e` (Ubuntu), `macos-build-and-test` (`macos-latest` `.app`/`.dmg` + Playwright smoke), `android-apk-and-emulator` (Ubuntu KVM API 34 Pixel 6 emulator boot, APK install, `MainActivity` launch, crash-free logcat, live screencap), `windows-build` (`windows-latest` native `.exe`) |

Status legend:
- `[x]` **Verified**: Implemented end-to-end across Rust core, local persistence/RPC, React/Looseleaf UI, and automated tests/builds.
- `[-]` **Intentionally Excluded**: Cloud/SaaS non-local functionality permanently out of scope by design.

---

## 1. Workspaces, Storage & Local Persistence

| Feature | Model / RPC Coverage | Implemented Crate(s) | Status | Verification Evidence |
| --- | --- | --- | --- | --- |
| Multi-workspace management (create, switch, rename, icon, delete) | `Workspace`, `WorkspaceMeta`, `ListWorkspaces`..`DeleteWorkspace` | `la-storage`, `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `la-storage` (8 tests), `e2e/01-workspace-views.spec.ts` |
| SQLite WAL local database + schema migrations | Persistent store for workspaces, docs, databases, org, history | `la-storage` | `[x]` Verified | `la-storage` (8 tests), `la-engine` reload persistence tests, `e2e/02-page-editor.spec.ts`, `e2e/03-database.spec.ts` |
| SHA-256 content-addressed binary blob store (images, attachments, covers) | `BlobMeta`, `BlobData`, `ListBlobs`, `DeleteBlob`, `/blobs` | `la-storage`, `la-server`, `src-tauri` | `[x]` Verified | `la-storage` (8 tests), `la-server` (5 HTTP tests), `src-tauri` (4 tests) |
| Workspace-wide custom document property definitions (Text, Number, Checkbox, Date, Tags) | `CustomPropertyDef`, `CustomPropertyType`, `CustomPropertyValue` | `la-model`, `la-storage`, `la-query`, `la-engine` | `[x]` Verified | `la-model` (7 tests), `la-query` (11 tests), `la-engine` (49 tests) |
| Local undo/redo stack + deterministic CRDT op-log | `Undo`, `Redo`, `UndoRedoResult` | `la-crdt`, `la-engine`, `apps/web` | `[x]` Verified | `la-crdt` (17 property + 8 undo tests), `e2e/02-page-editor.spec.ts` |
| Point-in-time local doc history snapshots & restore | `DocSnapshot`, `DocSnapshotMeta`, `CreateSnapshot`..`RestoreSnapshot` | `la-crdt`, `la-storage`, `la-engine` | `[x]` Verified | `la-crdt` (25 tests), `la-engine` (49 tests) |
| Full `.la-archive.zip` portable workspace backup & restore | `ExportWorkspaceZip`, `ImportWorkspaceZip` | `la-io`, `la-engine`, `apps/web` | `[x]` Verified | `la-io` (11 tests), `la-engine` (49 tests), `e2e/05-search-io-themes.spec.ts` |

---

## 2. Page Editor (Structured Block Document)

| Feature | Model / RPC Coverage | Implemented Crate(s) | Status | Verification Evidence |
| --- | --- | --- | --- | --- |
| Dual-mode Page ↔ Edgeless switching per doc | `DocMode::Page` / `DocMode::Edgeless`, `DocMeta.primary_mode` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/04-edgeless-whiteboard.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Paragraph & Headings H1–H6 with collapsible toggles | `BlockKind::Paragraph`, `BlockKind::Heading { level, collapsed }` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `la-model` (7 tests), `e2e/02-page-editor.spec.ts` |
| Bulleted, Numbered & Todo lists (nested + collapsible + checked) | `BulletedList`, `NumberedList`, `TodoList` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Blockquotes & Callouts (icon + tone) | `Quote`, `Callout { icon, tone }` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Code blocks (language, caption, line numbers, wrap, Code/Preview/Split for Mermaid/HTML/SVG) | `Code { language, caption, line_numbers, wrap, preview_mode }` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Block LaTeX & inline LaTeX equations (offline KaTeX) | `BlockKind::Latex`, `TextMarks.inline_latex` | `la-model`, `apps/web` | `[x]` Verified | Offline KaTeX fonts bundled in `apps/web/dist`, `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Horizontal Divider | `BlockKind::Divider` | `la-model`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts` |
| Images (local blob, caption, width/height resize, rotation) | `BlockKind::Image` | `la-model`, `la-storage`, `apps/web` | `[x]` Verified | `la-storage` (8 tests), `la-engine` (49 tests), `apps/web` |
| File Attachments (local blob, filename, mime, size) | `BlockKind::Attachment` | `la-model`, `la-storage`, `apps/web` | `[x]` Verified | `la-storage` (8 tests), `la-engine` (49 tests), `apps/web` |
| Web Bookmarks & Web Embeds (Generic, YouTube, Vimeo, Figma, GitHub, Loom, Excalidraw, PDF) | `BlockKind::Bookmark`, `BlockKind::EmbedWeb` | `la-model`, `apps/web` | `[x]` Verified | `la-model` (7 tests), `apps/web` block renderer |
| Simple Markdown-style tables (headers, rich-text cells, alignments) | `BlockKind::SimpleTable` | `la-model`, `la-io`, `apps/web` | `[x]` Verified | `la-io` (11 tests), `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Inline Database block | `BlockKind::Database { database_id }` | `la-model`, `la-query`, `apps/web` | `[x]` Verified | `e2e/03-database.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Embedded Document & Synced Block references | `BlockKind::EmbedDoc { target_doc_id, style }` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `e2e/02-page-editor.spec.ts` |
| SurfaceRef (Page reference jumping to Edgeless frame/element) | `BlockKind::SurfaceRef { target_element_id, caption }` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/01-workspace-views.spec.ts`, `e2e/04-edgeless-whiteboard.spec.ts` |
| NoteContainer (Page ↔ Edgeless NoteCard bridge + paper stock) | `BlockKind::NoteContainer` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/04-edgeless-whiteboard.spec.ts` |
| Rich-text inline marks (bold, italic, underline, strike, code, color, highlight, link, `@doc`, `@date`, comment anchor) | `RichTextSpan`, `TextMarks` | `la-model`, `la-storage`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts` (includes CJK IME composition & `[[wiki]]` mentions) |
| Drag-and-drop block reordering & nesting, slash menu (`/`), markdown shortcuts, mobile IME toolbar | `InsertBlock`, `UpdateBlock`, `MoveBlock`, `DeleteBlock`, `ReplaceDocBlocks` | `la-engine`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts`, `e2e/06-mobile-android.spec.ts` |
| Table of Contents outline, word/block counts, full-width toggle, cover image | `DocMeta`, `DocSummary` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Local margin comments & threaded replies with resolve toggle | `LocalComment`, `CommentReply`, `AddComment`..`DeleteComment` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `e2e/01-workspace-views.spec.ts` |

---

## 3. Edgeless Mode (Infinite Canvas & Whiteboard)

| Feature | Model / RPC Coverage | Implemented Crate(s) | Status | Verification Evidence |
| --- | --- | --- | --- | --- |
| Infinite pan/zoom viewport with DotGrid, Graph, Blank, or Desk background | `Viewport`, `EdgelessBackground`, `UpdateViewport` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts`, `e2e/06-mobile-android.spec.ts` |
| Note Cards bridged to Page mode (paper stock, showInPage, collapse) | `ElementKind::NoteCard` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `e2e/04-edgeless-whiteboard.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Sticky Notes (Yellow, Green, Orange, Pink, Blue; tactile tilt) | `ElementKind::StickyNote`, `StickyColor` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `e2e/04-edgeless-whiteboard.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Freeform Edgeless Text (rich spans, font family, size, color, alignment) | `ElementKind::EdgelessText` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts` |
| Shapes (Rect, RoundedRect, Ellipse, Diamond, Triangle) in Scribbled or General style | `ElementKind::Shape`, `ShapeType`, `ShapeStyle` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts` |
| Smart Connectors (Straight, Orthogonal, Curve; element anchors & free points; arrowheads; labels; auto-routing) | `ElementKind::Connector`, `ConnectorEndpoint`, `PointStyle`, `RouteConnector` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts` (live reroute verified) |
| Freehand Brush (Felt, Graphite, Marker with pressure points), Eraser & Highlighter | `ElementKind::Brush`, `ElementKind::Highlighter`, `PenKind` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts` |
| Interactive Mindmaps (Right, Left, Balanced layouts; 4 styles; collapse/expand; auto-layout) | `ElementKind::Mindmap`, `MindmapNode`, `AutoLayoutMindmap` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts` |
| Presentation Frames (Custom, 16:9, 4:3, A4, Letter, Square; slide order; slide navigator & laser pointer) | `ElementKind::Frame`, `FramePreset` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Groups, locking, opacity, rotation, z-ordering, alignment & distribution | `ElementKind::Group`, `AlignElements`, `ReorderElements`, `GroupElements`, `UngroupElement` | `la-model`, `la-canvas`, `la-engine`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `la-engine` (49 tests) |
| Canvas Media Embeds (images, attachments, bookmarks on canvas) | `ElementKind::MediaEmbed` | `la-model`, `la-canvas`, `apps/web` | `[x]` Verified | `la-model` (7 tests), `la-canvas` (26 tests), `apps/web` |
| Vector SVG export of canvas or specific frame | `ExportCanvasSvg` | `la-canvas`, `la-engine`, `apps/web` | `[x]` Verified | `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts` |

---

## 4. Structured Databases

| Feature | Model / RPC Coverage | Implemented Crate(s) | Status | Verification Evidence |
| --- | --- | --- | --- | --- |
| 5 database views: Table, Kanban, Calendar, Gallery, List | `DbView`, `DbViewKind` | `la-model`, `la-query`, `apps/web` | `[x]` Verified | `la-query` (11 tests), `e2e/03-database.spec.ts`, `e2e/07-screenshots.spec.ts` |
| 12 column types: Title, Text, Number (Plain/Percent/Currency), Select, MultiSelect, Checkbox, Date, Progress, Link, CreatedTime, UpdatedTime, Image | `DbColumn`, `DbColumnType`, `NumberFormat`, `SelectOption`, `DbCellValue` | `la-model`, `la-query`, `apps/web` | `[x]` Verified | `la-query` (11 tests), `e2e/03-database.spec.ts` |
| Multi-clause filters, multi-column sorting, and grouping | `DbFilter`, `DbSort`, `DbGroupBy`, `QueryDatabaseView`, `QueriedDatabaseView` | `la-query`, `la-engine`, `apps/web` | `[x]` Verified | `la-query` (11 tests), `la-engine` (49 tests), `e2e/03-database.spec.ts` |
| Row ↔ Document linking & Row Detail Drawer (open any database row as a full dual-mode doc) | `DbRow.doc_id`, `AddDatabaseRow { create_doc }` | `la-model`, `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `e2e/03-database.spec.ts` |

---

## 5. Organization, Discovery, Journals & Templates

| Feature | Model / RPC Coverage | Implemented Crate(s) | Status | Verification Evidence |
| --- | --- | --- | --- | --- |
| Smart Collections with pinned `allowList`, AND/OR rules, group-by & order-by | `Collection`, `CollectionRule`, `GroupByParams`, `OrderByParams`, `EvaluateCollection` | `la-model`, `la-query`, `la-engine`, `apps/web` | `[x]` Verified | `la-query` (11 tests), `la-engine` (49 tests), `e2e/01-workspace-views.spec.ts` |
| Complete AFFiNE FilterMethod set (all 11 date predicates/presets + 4 set ops + 4 equality/empty + 10 numeric/string ops) | `FilterMethod` (29 variants), `FilterValue`, `RuleField` | `la-model`, `la-query` | `[x]` Verified | `la-model` (7 tests), `la-query` (11 tests) |
| Nested Folders, color-coded Tags, Favorites sidebar pinning, Multi-Tab & Split View | `FolderNode`, `Tag`, `FavoriteItem`, `FavoriteTarget` | `la-model`, `la-storage`, `la-engine`, `apps/web` | `[x]` Verified | `la-storage` (8 tests), `e2e/01-workspace-views.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Daily Journals with calendar month picker, week-start preference, and default journal template | `GetOrCreateJournal`, `ListJournalsByMonth`, `WorkspaceSettings.default_journal_template_id` | `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `e2e/01-workspace-views.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Document Templates & "Save as Template" | `DocMeta.is_template`, `CreateDoc { template_id }`, `SaveDocAsTemplate` | `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `e2e/01-workspace-views.spec.ts` |
| Trash bin (soft delete, restore, permanent delete, empty trash) | `TrashDoc`, `RestoreDoc`, `DeleteDocPermanently`, `EmptyTrash` | `la-engine`, `apps/web` | `[x]` Verified | `la-engine` (49 tests), `e2e/01-workspace-views.spec.ts` |
| Bidirectional Link Graph & Backlinks panel | `LinkGraph`, `BacklinkItem`, `GetBacklinks`, `GetLinkGraph` | `la-storage`, `la-engine`, `apps/web` | `[x]` Verified | `la-storage` (8 tests), `e2e/01-workspace-views.spec.ts`, `e2e/02-page-editor.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Local SQLite FTS5 Full-Text Search & Cmd/Ctrl+K Quick Switcher | `SearchQuery`, `SearchHit`, `Search` | `la-search`, `la-engine`, `apps/web` | `[x]` Verified | `la-search` (7 tests), `e2e/05-search-io-themes.spec.ts`, `e2e/07-screenshots.spec.ts` |

---

## 6. Import, Export, Appearance & Native Cross-Platform Packaging

| Feature | Model / RPC Coverage | Implemented Crate(s) | Status | Verification Evidence |
| --- | --- | --- | --- | --- |
| Document export: Markdown, HTML, JSON, SVG | `ExportDoc`, `ExportFormat`, `ExportedFile` | `la-io`, `la-canvas`, `la-engine`, `apps/web` | `[x]` Verified | `la-io` (11 tests), `la-canvas` (26 tests), `e2e/04-edgeless-whiteboard.spec.ts`, `e2e/05-search-io-themes.spec.ts` |
| Document import: Markdown, HTML, JSON | `ImportDoc`, `ImportFormat`, `ImportedDocResult` | `la-io`, `la-engine`, `apps/web` | `[x]` Verified | `la-io` (11 tests), `e2e/05-search-io-themes.spec.ts` |
| 4 Looseleaf themes (Light Desk, Dark Chalkboard, Forest, Zine) | `Theme` | `la-model`, `apps/web` | `[x]` Verified | `e2e/05-search-io-themes.spec.ts`, `e2e/07-screenshots.spec.ts` (all 4 themes captured & audited) |
| 19 Looseleaf Paper Stocks, 3 Density modes, Reduced Motion, 6 Font Voices (100% local Kevin Sans + IBM Plex Mono) | `PaperStock`, `Density`, `ReducedMotion`, `FontFamily` | `la-model`, `apps/web` | `[x]` Verified | `e2e/05-search-io-themes.spec.ts`, `e2e/07-screenshots.spec.ts` |
| Native Desktop Shell (macOS `.app`/`.dmg`, Linux binary, Windows `.exe`) via Tauri v2 | `la_rpc`, `la_upload_blob`, `la_get_blob_base64`, `la_health`, desktop menu | `src-tauri`, `apps/web` | `[x]` Verified | Local Linux release build (`src-tauri/target/release/looseleaf-affine`), `src-tauri` (4 tests), GitHub Actions `macos-build-and-test` & `windows-build` |
| Native Android APK (`aarch64` + `x86_64`) + Responsive Mobile Shell | `com.looseleaf.affine`, `adjustResize`, `usesCleartextTraffic="false"`, mobile bars & IME toolbar | `src-tauri`, `apps/web` | `[x]` Verified | Local universal debug APK verified via `apkanalyzer`/`unzip -l`, `e2e/06-mobile-android.spec.ts`, GitHub Actions `android-apk-and-emulator` KVM launch & screenshot |

---

## 7. Intentionally Excluded Cloud / Non-Local Features

The following AFFiNE cloud/SaaS features are **intentionally excluded (`[-]`) and permanently out of scope** by design (100% local-first, zero cloud):

- `[-]` User registration, login, OAuth, sessions, and workspace accounts
- `[-]` Cloud workspace synchronization, WebSocket multiplayer cursors, and remote CRDT relays
- `[-]` Billing, subscriptions, quotas, and license gating
- `[-]` Public cloud publishing / share links
- `[-]` Remote AI / LLM provider APIs and telemetry
