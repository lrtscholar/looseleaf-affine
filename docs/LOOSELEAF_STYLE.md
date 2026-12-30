# Looseleaf Style Guide

Looseleaf AFFiNE adopts the tactile stationery design system of **Looseleaf** (MIT License) so every document, sticky note, database table, and infinite whiteboard feels like real paper, ink, and drafting tools on a quiet desk — never a sterile SaaS dashboard.

---

## 1. Visual Metaphor Mapping (AFFiNE → Looseleaf)

| AFFiNE Concept | Looseleaf Surface & Component |
| --- | --- |
| App Canvas / Workspace Shell | `<Desk>` (`--ll-desk` / `--ll-desk-deep` tabletop) |
| Navigation Sidebar | `<Sidebar>` on Order Pad stock (`--ll-pad`, `--ll-pad-rule`) |
| Page Mode Document | `<Paper>` sheet (user-selectable `PaperStock`, optional ruled lines, subtle tilt in calm/comfortable mode) |
| Edgeless Infinite Whiteboard | Drafting desk surface (`DotGrid`, `Graph`, `Blank`, or `Desk` mat) |
| Edgeless Note Card | `<Paper stock={...}>` card bridged to `NoteContainer` |
| Sticky Notes | `<StickyNote>` in 5 authentic stocks (`sticky-yellow`, `sticky-green`, `sticky-orange`, `sticky-pink`, `sticky-blue`) |
| Structured Database (Table) | `<Paper stock="ledger">` / `<Table>` with ledger ruling and monospace numbers |
| Structured Database (Kanban) | `<Corkboard>` columns with pinned `<IndexCard>` records |
| Callout & Quote Blocks | `<Callout>` and `<Quote>` with drawn ink rails and accent markers |
| Code Blocks | `<CodeBlock>` using locally bundled `IBM Plex Mono` |
| Tags & Select Options | `<LabelTag>` / `<Badge>` with stationery accents (`tomato`, `tangerine`, `lemon`, `grass`, `teal`, `sky`, `grape`, `bubblegum`) |
| Quick Switcher & Slash Menu | `<Command>` slip popover (`--ll-slip`) with drawn focus rings |
| Margin Comments | `<Paper stock="slip">` margin annotations with tape/pin fasteners |

---

## 2. Themes (`Theme` Enum)

All themes are controlled via root classes/attributes in `apps/web/src/styles/themes.css` and persisted in `WorkspaceSettings.theme`:

| `Theme` Wire Value | DOM Selector | Palette Character |
| --- | --- | --- |
| `"lightDesk"` | `:root` (default) | Mint-sage desk (`#a8c8bb`), warm cream paper (`#f8f5ee`), espresso ink (`#2a2420`), cobalt link ink (`#2c4f9e`), terracotta marker (`#df6b3c`) |
| `"darkChalkboard"` | `.dark` | Deep charcoal-slate desk (`#1b2022`), chalkboard sheet (`#24282b`), chalk cream ink (`#ece6d9`), chalk blue (`#82b4f5`), terracotta (`#e87a4e`), `--ll-shadow-k: 2.5`, WCAG AA >= 4.5:1 contrast |
| `"forest"` | `[data-theme="forest"]` | Authentic Looseleaf botanical forest stationery palette |
| `"zine"` | `[data-theme="zine"]` | Authentic Looseleaf risograph zine palette |

---

## 3. Paper Stocks (`PaperStock` Enum)

`PaperStock` serializes in `kebab-case` so it passes straight into Looseleaf's `<Paper stock={...}>` without translation:

- **Primary writing sheets**: `paper`, `card`, `slip`, `index-card`, `graph`, `dot-grid`, `pad`, `ledger`, `check`, `parchment`
- **Specialty textures**: `kraft`, `napkin`, `photo`, `receipt`
- **Sticky stocks**: `sticky-yellow`, `sticky-green`, `sticky-orange`, `sticky-pink`, `sticky-blue`

---

## 4. Typography (`FontFamily` Enum — 100% Offline)

Zero external Google Fonts or CDN links are permitted. All fonts load from local bundle assets:

| `FontFamily` Wire Value | Font Stack | Source |
| --- | --- | --- |
| `"hand"` | `"Kevin Sans Hand", "Kevin Sans", sans-serif` | `/fonts/KevinSans-{Regular,Bold}.woff2` (MIT) |
| `"script"` | `"Kevin Sans Script", "Kevin Sans", cursive` | `/fonts/KevinSans-{Regular,Bold}.woff2` (MIT) |
| `"type"` | `"Kevin Sans Type", "Kevin Sans", monospace` | `/fonts/KevinSans-{Regular,Bold}.woff2` (MIT) |
| `"mono"` | `"IBM Plex Mono", ui-monospace, monospace` | `@fontsource/ibm-plex-mono` (SIL OFL 1.1) |
| `"sans"` | System geometric sans stack | OS local |
| `"serif"` | System editorial serif stack | OS local |

---

## 5. Density, Motion & Ink Engine Knobs

- **Density (`WorkspaceSettings.density`)**: Maps to `[data-density="comfortable" | "compact" | "calm"]`.
  - `comfortable`: Standard Looseleaf stationery rhythm (28px ruled pitch, natural sheet tilt).
  - `compact`: Denser spacing for large databases, sidebars, and power-user workflows.
  - `calm`: Reduced decorative wobble, wider margins, softer visual rhythm for long-form writing.
- **Reduced Motion (`WorkspaceSettings.reducedMotion`)**:
  - `"system"`: Honors `@media (prefers-reduced-motion: reduce)`.
  - `"reduce"`: Forces zero ink boil, zero sheet tilt transitions, instant popovers.
  - `"full"`: Enables subtle Looseleaf hand-drawn boil and tactile transitions.
- **Ink Engine Knobs**: Looseleaf's SVG ink engine exposes CSS custom properties `--ll-wobble`, `--ll-stroke-fine`, `--ll-misreg-k`, `--ll-shadow-k`, and `--ll-tilt-max` so hand-drawn strokes and shapes stay crisp at any zoom level.
