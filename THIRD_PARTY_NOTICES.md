# Third-Party Notices & Clean-Room Statement

Looseleaf AFFiNE is licensed under the MIT License (see `LICENSE`). It incorporates open-source design system assets, fonts, and libraries under their respective licenses, and implements its local-first knowledge-base and whiteboard architecture via clean-room Rust engineering.

---

## 1. Clean-Room Notice (AFFiNE Concepts)

Looseleaf AFFiNE is an independent, clean-room reengineering of local-first dual-mode (Page + Edgeless canvas) knowledge-base, structured database, and personal workspace workflows inspired by the user-facing concepts of AFFiNE.

- **Zero code copied from AFFiNE**: No source code, schema, binary, or implementation has been copied, derived, or adapted from `toeverything/AFFiNE`, `packages/backend`, or `packages/common/native`.
- **100% local-first scope**: All cloud sync, user accounts, authentication, billing/subscriptions, real-time remote multiplayer, and remote AI services are intentionally omitted.
- "AFFiNE" is referenced solely to describe user-facing workflow parity and conceptual inspiration.

---

## 2. Looseleaf Design System (MIT License)

Portions of the frontend stationery design system, CSS tokens, SVG ink engine, paper stocks, icons, and React UI primitives under `apps/web/` are vendored and adapted from **Looseleaf**:

- **Source**: <https://github.com/kevintngo/looseleaf>
- **License**: MIT License
- **Copyright**: `Copyright (c) 2026 Looseleaf contributors`

```text
MIT License

Copyright (c) 2026 Looseleaf contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

## 3. Kevin Sans Font (MIT License)

The bundled offline hand-drawn font files (`KevinSans-Regular.woff2` and `KevinSans-Bold.woff2`, used for `Kevin Sans`, `Kevin Sans Hand`, `Kevin Sans Script`, and `Kevin Sans Type`) are distributed with Looseleaf under the MIT License:

- **Source**: <https://github.com/kevintngo/looseleaf>
- **License**: MIT License
- **Copyright**: `Copyright (c) 2026 Looseleaf contributors`

---

## 4. IBM Plex Mono (SIL Open Font License 1.1)

Monospace code and ledger typography uses **IBM Plex Mono**, bundled locally via `@fontsource/ibm-plex-mono` with zero external CDN requests:

- **Source**: <https://github.com/IBM/plex> / `@fontsource/ibm-plex-mono`
- **License**: SIL Open Font License, Version 1.1 (OFL-1.1)
- **Copyright**: `Copyright © 2017 IBM Corp.`

```text
This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is available with a FAQ at: https://scripts.sil.org/OFL
```

---

## 5. Additional Open-Source Dependencies

- **Rust crates**: `serde`, `serde_json`, `chrono`, `uuid`, `thiserror`, `anyhow`, `rusqlite` (bundling SQLite, Public Domain), `sha2`, `hex`, `pulldown-cmark`, `zip`, `axum`, `tokio`, `tower-http`, `tracing`, `tracing-subscriber`, `parking_lot`, `tempfile`, `base64`, `url`, `regex` — licensed under MIT / Apache-2.0 / Public Domain as declared in each crate's manifest.
- **Frontend packages**: React, Vite, Tailwind CSS v4, Radix UI, KaTeX, Mermaid, `cmdk`, `sonner`, `vaul`, `react-resizable-panels`, `react-day-picker`, `date-fns`, `clsx`, `tailwind-merge`, `class-variance-authority`, `@tauri-apps/api` — licensed under MIT / Apache-2.0 as declared in `apps/web/package.json`.
