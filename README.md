# Looseleaf AFFiNE

A 100% local-first, offline-first personal knowledge base, block editor, infinite whiteboard (Edgeless canvas), and structured database workspace — cleanly reengineered from scratch in **Rust** and dressed in the tactile stationery aesthetic of **Looseleaf**.

- **Zero cloud lock-in**: No accounts, no telemetry, no remote sync servers, no billing walls, no remote AI calls, and zero external CDN requests.
- **Dual-mode documents**: Seamlessly toggle any document between **Page** (structured paper sheet with rich blocks, LaTeX, tables, and embedded databases) and **Edgeless** (infinite drafting desk with note cards, sticky notes, hand-drawn shapes, smart connectors, freehand ink, mindmaps, and presentation frames).
- **Local Rust engine**: SQLite + FTS5 full-text search, SHA-256 content-addressed blobs, append-only CRDT undo/redo & snapshot history, deterministic query/collection evaluator, and SVG/Markdown/HTML/ZIP I/O.
- **Tactile Looseleaf UI**: Authentic offline paper stocks (`paper`, `index-card`, `graph`, `dot-grid`, `ledger`, `pad`, `parchment`, and more), hand-drawn SVG ink engine, four themes (**Light Desk**, **Dark Chalkboard**, **Forest**, **Zine**), and locally bundled **Kevin Sans** + **IBM Plex Mono** typography.

## Workspace Layout

| Path | Responsibility |
| --- | --- |
| `crates/la-model` | Shared domain models, wire DTOs, and unified `RpcRequest` / `RpcResponse` contract |
| `crates/la-crdt` | Local operation log, deterministic conflict-free merging, undo/redo stacks, and document snapshots |
| `crates/la-storage` | SQLite WAL persistence, migrations, content-addressed blob store, and link extraction |
| `crates/la-search` | SQLite FTS5 full-text indexing, snippet highlighting, and quick-switcher ranking |
| `crates/la-query` | Collection rule evaluator (all AFFiNE filter predicates & date presets) and Database view query engine |
| `crates/la-canvas` | Edgeless geometry, hit-testing, alignment/distribution, connector routing, mindmap layout, and SVG export |
| `crates/la-io` | Markdown, HTML, JSON, and ZIP workspace archive import/export |
| `crates/la-engine` | High-level local workspace engine dispatching `RpcRequest` -> `RpcResponse` |
| `crates/la-server` | Localhost-only Axum HTTP server (`/api/rpc`, `/blobs`, static web UI) |
| `apps/web` | Vite + React 19 + TypeScript + Tailwind v4 frontend built on the offline Looseleaf Design System |

## Quick Start

```bash
# Run Rust workspace unit & integration tests
cargo test --workspace

# Run strict Rust lint checks
cargo clippy --workspace --all-targets -- -D warnings

# Run local backend server (default http://127.0.0.1:4177)
cargo run -p la-server

# Run frontend development server
cd apps/web && npm install && npm run dev
```

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — Clean-room crate DAG, storage schema, and dual Tauri/HTTP transport
- [API Contract](docs/API_CONTRACT.md) — Exact JSON wire format, serde conventions, and RPC command reference
- [Feature Parity Matrix](docs/PARITY_MATRIX.md) — Complete AFFiNE local-first feature parity checklist
- [Looseleaf Style Guide](docs/LOOSELEAF_STYLE.md) — Paper stocks, themes, typography, density, and ink tokens
- [Third-Party Notices](THIRD_PARTY_NOTICES.md) — MIT/OFL attributions and clean-room notice

## License

MIT License — see [LICENSE](LICENSE).
