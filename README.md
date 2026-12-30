# Looseleaf AFFiNE

A 100% local-first, offline-first personal knowledge base, block editor, infinite whiteboard (Edgeless canvas), and structured database workspace — cleanly reengineered from scratch in **Rust** and dressed in the tactile stationery aesthetic of **Looseleaf**.

- **Zero cloud lock-in**: No accounts, no telemetry, no remote sync servers, no billing walls, no remote AI calls, and zero external CDN requests.
- **Dual-mode documents**: Seamlessly toggle any document between **Page** (structured paper sheet with rich blocks, offline KaTeX, Mermaid/HTML/SVG previews, tables, and embedded databases) and **Edgeless** (infinite drafting desk with note cards, sticky notes, hand-drawn shapes, smart connectors, freehand ink + eraser, interactive mindmaps, and presentation frames).
- **Local Rust engine**: SQLite WAL + FTS5 BM25 full-text search, SHA-256 content-addressed blobs, append-only CRDT undo/redo & snapshot history, deterministic query/collection evaluator, and SVG/Markdown/HTML/JSON/ZIP I/O.
- **Tactile Looseleaf UI**: Authentic offline paper stocks (`paper`, `index-card`, `graph`, `dot-grid`, `ledger`, `pad`, `parchment`, and more), hand-drawn SVG ink engine, four themes (**Light Desk**, **Dark Chalkboard**, **Forest**, **Zine**), responsive mobile/Android editing toolbar, and locally bundled **Kevin Sans** + **IBM Plex Mono** typography.
- **Native Cross-Platform Packaging**: Single Tauri v2 shell (`src-tauri`) compiling to **macOS (`.app`/`.dmg`)**, **Linux**, **Windows (`.exe`)**, and **Android (`.apk`, `arm64-v8a` + `x86_64`)**, plus a localhost-only **Axum HTTP server** (`la-server`) for browser/dev workflows.

## Workspace Layout

| Path | Responsibility |
| --- | --- |
| `crates/la-model` | Shared domain models, wire DTOs, and unified `RpcRequest` / `RpcResponse` contract (7 tests) |
| `crates/la-crdt` | Local operation log, deterministic conflict-free merging, undo/redo stacks, and document snapshots (25 tests) |
| `crates/la-storage` | SQLite WAL persistence, migrations, content-addressed blob store, and link extraction (8 tests) |
| `crates/la-search` | SQLite FTS5 full-text indexing, snippet highlighting, and quick-switcher ranking (7 tests) |
| `crates/la-query` | Collection rule evaluator (all 29 AFFiNE filter predicates & date presets) and 5-view Database query engine (11 tests) |
| `crates/la-canvas` | Edgeless geometry, hit-testing, alignment/distribution, smart connector routing, mindmap layout, and SVG export (26 tests) |
| `crates/la-io` | Markdown, HTML, JSON, and `.la-archive.zip` workspace archive import/export (11 tests) |
| `crates/la-engine` | High-level local workspace engine dispatching `RpcRequest` -> `RpcResponse` (49 tests) |
| `crates/la-server` | Localhost-only Axum HTTP server (`/api/rpc`, `/blobs`, static web UI) (5 tests) |
| `src-tauri` | Tauri v2 desktop & Android native shell embedding `la-engine` directly over IPC (`la_rpc`, `la_upload_blob`, `la_get_blob_base64`, `la_health`) (4 tests) |
| `apps/web` | Vite + React 19 + TypeScript + Tailwind v4 frontend built on the offline Looseleaf Design System + 7 Playwright E2E specs |

## Quick Start — Local Web Server Mode

```bash
# 1. Run all 153 Rust tests and strict Clippy checks (0 warnings)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# 2. Install frontend dependencies, typecheck, and build production bundle
npm --prefix apps/web ci
npm --prefix apps/web run typecheck
npm --prefix apps/web run build

# 3. Launch localhost-only server (serves apps/web/dist at http://127.0.0.1:4177)
cargo run -p la-server -- --web-dir apps/web/dist
```

For hot-reloading frontend development, run `cargo run -p la-server` in one terminal and `npm --prefix apps/web run dev` in another.

## Playwright End-to-End Suite (7 Specs & 14 Visual Views)

```bash
cargo build -p la-server
npm --prefix apps/web run build
npx --prefix apps/web playwright install chromium --with-deps
LA_SCREENSHOT_DIR=./e2e-screenshots npm --prefix apps/web run test:e2e
```

## Native Desktop Builds (macOS, Linux, Windows)

All desktop targets bundle `apps/web/dist` directly into the native binary via Tauri v2 (`tauri-codegen` `EmbeddedAssets`) with zero runtime Node.js requirement.

### macOS (`.app` & `.dmg`)

```bash
npm --prefix apps/web ci
npx --prefix apps/web tauri build --bundles app,dmg
# Outputs:
#   src-tauri/target/release/bundle/macos/Looseleaf AFFiNE.app
#   src-tauri/target/release/bundle/dmg/Looseleaf AFFiNE_*.dmg
```

### Linux (Native Binary / `.deb` / `.AppImage`)

Requires standard WebKitGTK 4.1 & GTK 3 dev headers (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`).

```bash
npm --prefix apps/web ci
npm --prefix apps/web run build
# Compile native release binary directly:
cargo build --release --manifest-path src-tauri/Cargo.toml
# Binary: src-tauri/target/release/looseleaf-affine

# Or package full Linux bundles (.deb, .AppImage):
npx --prefix apps/web tauri build
```

### Windows (`.exe` / NSIS / MSI)

```powershell
npm --prefix apps/web ci
npm --prefix apps/web run build
# Compile native Windows executable without installer packaging:
npx --prefix apps/web tauri build --no-bundle
# Binary: src-tauri\target\release\looseleaf-affine.exe
```

## Native Android APK & Emulator

### Prerequisites

- **JDK 17+** (`JAVA_HOME`)
- **Android SDK** (`ANDROID_HOME`) with `platforms;android-35`, `platforms;android-36`, `build-tools;35.0.0`, `build-tools;36.0.0`, and **NDK `27.2.12479018`** (`NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018`)
- **Rust Android targets**:
  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  ```

### Build Universal Debug APK (`arm64-v8a` + `x86_64`)

The Android project configuration under `src-tauri/gen/android/` is preconfigured with `android:windowSoftInputMode="adjustResize"` (for clean Android IME + Mobile Formatting Toolbar behavior) and `android:usesCleartextTraffic="false"` (100% offline-first).

```bash
export ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export NDK_HOME="$ANDROID_HOME/ndk/27.2.12479018"
export JAVA_HOME="$(dirname "$(dirname "$(readlink -f "$(which javac)")")")"

npm --prefix apps/web ci
npx --prefix apps/web tauri android build --apk --debug --target aarch64 --target x86_64 --ci
```

The built universal debug APK is written to:
```
src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
```

Verify the compiled APK with `apkanalyzer` and `unzip`:

```bash
APK=src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
apkanalyzer manifest application-id "$APK"   # -> com.looseleaf.affine
apkanalyzer apk summary "$APK"
unzip -l "$APK" | grep liblooseleaf_affine_lib.so
# -> lib/arm64-v8a/liblooseleaf_affine_lib.so
# -> lib/x86_64/liblooseleaf_affine_lib.so
```

Note: In Tauri v2, `frontendDist` (`index.html`, `fonts/KevinSans-*.woff2`, KaTeX, IBM Plex Mono, and JS/CSS bundles) is embedded directly into `liblooseleaf_affine_lib.so` via `tauri-codegen` `EmbeddedAssets` and served offline inside the Android WebView.

### Running on an Android Emulator (KVM)

```bash
adb wait-for-device
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
adb shell am start -W -n com.looseleaf.affine/.MainActivity
adb shell pidof com.looseleaf.affine
adb exec-out screencap -p > android-emulator-screenshot.png
```

## Continuous Integration (`.github/workflows/ci.yml`)

Every push to `main` and pull request runs 4 automated jobs across Ubuntu, macOS, Android, and Windows:

| Job | Runner | Verification |
| --- | --- | --- |
| `rust-and-web-e2e` | `ubuntu-latest` | 149 workspace Rust tests, strict `clippy -D warnings`, web typecheck/build, full 7/7 Playwright E2E suite + 14 uploaded visual screenshots |
| `macos-build-and-test` | `macos-latest` | 153 Rust + Tauri tests, native macOS `.app` & `.dmg` bundle build + artifact upload, and macOS Playwright smoke specs |
| `android-apk-and-emulator` | `ubuntu-latest` (KVM) | Universal Android debug APK (`aarch64` + `x86_64`), `apkanalyzer` verification, live KVM Android API 34 (Pixel 6) emulator boot, `adb install`, `MainActivity` launch, crash-free logcat check, and uploaded APK + live emulator screenshot |
| `windows-build` | `windows-latest` | 153 Rust + Tauri tests, web production build, and native Windows `looseleaf-affine.exe` compilation |

> **Environment note**: On cloud Linux devboxes without `/dev/kvm`, local verification compiles and inspects the native Linux Tauri release binary and the universal Android debug `.apk` directly on the devbox, while hardware-accelerated KVM Android Emulator execution, native `macos-latest` `.app`/`.dmg` bundling, and `windows-latest` native builds execute live in GitHub Actions CI.

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — Clean-room crate DAG, storage schema, and dual Tauri/HTTP transport
- [API Contract](docs/API_CONTRACT.md) — Exact JSON wire format, serde conventions, and RPC command reference
- [Feature Parity Matrix](docs/PARITY_MATRIX.md) — Complete verified AFFiNE local-first feature parity checklist
- [Looseleaf Style Guide](docs/LOOSELEAF_STYLE.md) — Paper stocks, themes, typography, density, and ink tokens
- [Third-Party Notices](THIRD_PARTY_NOTICES.md) — MIT/OFL attributions and clean-room notice

## License

MIT License — see [LICENSE](LICENSE).
