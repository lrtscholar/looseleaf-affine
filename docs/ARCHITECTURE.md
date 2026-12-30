# Architecture

Looseleaf AFFiNE is a clean-room, 100% local-first Rust + React application. All state lives on the user's machine in SQLite + local content-addressed blob storage, exposed through a single typed JSON RPC contract over either Tauri v2 IPC (desktop) or a localhost-only Axum HTTP server (browser/dev/preview).

---

## 1. Crate Dependency Graph

```mermaid
flowchart TD
    web["apps/web (React 19 + Looseleaf UI)"]
    tauri["src-tauri (Tauri v2 Desktop Shell)"]
    server["crates/la-server (Localhost Axum HTTP)"]
    engine["crates/la-engine (Workspace Coordinator & RPC Dispatcher)"]
    crdt["crates/la-crdt (Op-Log, Undo/Redo, Snapshots)"]
    storage["crates/la-storage (SQLite WAL + SHA-256 Blobs)"]
    search["crates/la-search (SQLite FTS5 Search)"]
    query["crates/la-query (Collections & Database Evaluator)"]
    canvas["crates/la-canvas (Edgeless Geometry, Routing, Mindmap, SVG)"]
    io["crates/la-io (Markdown, HTML, JSON, ZIP I/O)"]
    model["crates/la-model (Domain Types & RPC Contract)"]

    web -->|"Tauri IPC: la_rpc"| tauri
    web -->|"HTTP: POST /api/rpc, /blobs"| server
    tauri --> engine
    server --> engine
    engine --> crdt
    engine --> storage
    engine --> search
    engine --> query
    engine --> canvas
    engine --> io
    crdt --> model
    storage --> model
    search --> model
    query --> model
    canvas --> model
    io --> model
```

### Crate Responsibilities

- **`crates/la-model`**: Zero-I/O pure Rust data model covering workspaces, dual-mode documents, 19 Page block kinds, rich text marks, 11 Edgeless element kinds, structured databases, smart collections, tags/folders/favorites, link graphs, search hits, and the complete `RpcRequest` / `RpcResponse` wire protocol.
- **`crates/la-crdt`**: Local-only deterministic operation log, per-document undo/redo history stacks, revision counters, and snapshot serialization/restoration.
- **`crates/la-storage`**: SQLite persistence (via `rusqlite` with bundled SQLite in WAL mode, foreign keys enabled), deterministic schema migrations, content-addressed SHA-256 binary blob storage on disk, and bidirectional link edge extraction (`@doc` + `EmbedDoc`).
- **`crates/la-search`**: SQLite FTS5 virtual tables indexing document titles, block text, code captions, canvas text/sticky notes/mindmaps, and database titles with BM25 ranking and snippet extraction.
- **`crates/la-query`**: Pure deterministic evaluator for:
  - Smart `Collection` rules (all 29 `FilterMethod` operators including rolling date windows `Last3Days`..`ThisYear`, AND/OR logic, grouping, ordering, and pinned `allowList`).
  - `DatabaseModel` views (`Table`, `Kanban`, `Calendar`, `Gallery`, `List` filtering, multi-sort, and grouping).
- **`crates/la-canvas`**: Pure 2D geometry engine for Edgeless: hit-testing, bounding boxes, snap guides, multi-selection align & distribute, z-order stacking, orthogonal/curved connector routing, automatic mindmap tree layout (`Right`, `Left`, `Balanced`), and standalone SVG rendering.
- **`crates/la-io`**: Clean-room Markdown (`pulldown-cmark`), HTML, JSON document import/export and portable `.la-archive.zip` workspace export/import (`zip` crate with deflate).
- **`crates/la-engine`**: Stateful coordinator holding storage, search, and CRDT state behind interior synchronization (`parking_lot`), exposing a single `handle(request: RpcRequest) -> RpcResponse` entrypoint plus blob read/write helpers.
- **`crates/la-server`**: Thin localhost-only (`127.0.0.1:4177`) Axum HTTP server serving `POST /api/rpc`, `POST /blobs`, `GET /blobs/:hash`, `GET /api/health`, and optional static frontend bundle.
- **`src-tauri`** *(excluded from root Cargo workspace so desktop Tauri builds independently)*: Wraps `la-engine` inside Tauri v2 IPC commands (`la_rpc`, `la_upload_blob`, `la_get_blob_base64`).

---

## 2. Dual-Mode Document Model

Every `Doc` owns **both** representations in one unified record:

1. **Page tree**: `root_block_ids: Vec<BlockId>` + `blocks: BTreeMap<BlockId, Block>`.
2. **Edgeless surface**: `elements: BTreeMap<ElementId, EdgelessElement>` + `viewport: Viewport`.

Bridging between modes is first-class:
- An Edgeless `ElementKind::NoteCard { block_id, stock, show_in_page, collapsed }` points to a `BlockKind::NoteContainer` in `doc.blocks`. When `show_in_page == true`, the note container's child blocks render in Page mode automatically.
- A Page `BlockKind::SurfaceRef { target_element_id, caption }` links directly to an Edgeless `Frame`, `Mindmap`, `Group`, or element so readers can jump straight to that canvas region.

---

## 3. On-Disk Data Directory Layout

Each local data root (defaulting to the platform app-data directory or `--data-dir`) stores:

```text
<data-dir>/
├── looseleaf-affine.db        # SQLite WAL database (workspaces, docs, dbs, org, FTS5, snapshots, op-log)
├── looseleaf-affine.db-wal
├── looseleaf-affine.db-shm
└── blobs/
    └── <sha256-prefix-2>/
        └── <sha256-hex>       # Immutable content-addressed binary file
```

- Blobs are deduplicated by lowercase SHA-256 hex digest and served with `Cache-Control: public, max-age=31536000, immutable`.
- Deleting a workspace removes its metadata rows and garbage-collects unreferenced blobs.

---

## 4. Local-Only Security & Offline Guarantees

1. **Loopback binding only**: `la-server` binds exclusively to `127.0.0.1` by default.
2. **Zero external network requests**: All fonts (`Kevin Sans`, `IBM Plex Mono`), CSS (`KaTeX`), icons, SVG paper textures, and libraries are bundled locally inside `apps/web`.
3. **No remote secrets or accounts**: Zero authentication endpoints, zero analytics, zero telemetry.
4. **Deterministic tests**: Every backend crate operates against temporary directories (`tempfile`) or in-memory SQLite databases, enabling fast, hermetic `cargo test --workspace`.
