import * as React from "react"
import { toast } from "sonner"

import type {
  CustomPropertyDef,
  CustomPropertyType,
  DefaultDocMode,
  Density,
  EdgelessBackground,
  FontFamily,
  ReducedMotion,
  Theme,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Icon, type IconName } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Kbd } from "@/components/ui/kbd"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { AiSettingsTab } from "@/features/ai"
import { cn } from "@/lib/utils"
import { isMacPlatform, PAPER_STOCK_CHOICES } from "@/store/iconSafety"
import { type SettingsTab, useWorkspace } from "@/store/workspaceStore"

const THEME_CARDS: ReadonlyArray<{
  id: Theme
  label: string
  subtitle: string
  icon: IconName
  testId: string
  deskHex: string
  paperHex: string
  inkHex: string
}> = [
  {
    id: "lightDesk",
    label: "Light Desk",
    subtitle: "Sage linen desk & warm cold-press cream paper",
    icon: "sun",
    testId: "theme-btn-light",
    deskHex: "#a8c8bb",
    paperHex: "#f8f5ee",
    inkHex: "#2a2420",
  },
  {
    id: "darkChalkboard",
    label: "Dark Chalkboard",
    subtitle: "Slate night desk & charcoal chalk-ink sheets",
    icon: "moon",
    testId: "theme-btn-dark",
    deskHex: "#1b2022",
    paperHex: "#24282b",
    inkHex: "#ece6d9",
  },
  {
    id: "forest",
    label: "Forest",
    subtitle: "Botanical sage stationery & deep woodland ink",
    icon: "map",
    testId: "theme-btn-forest",
    deskHex: "#cdd2bb",
    paperHex: "#f3eee0",
    inkHex: "#262c24",
  },
  {
    id: "zine",
    label: "Zine",
    subtitle: "Lilac cutting mat, risograph pink & electric blue ink",
    icon: "sparkles",
    testId: "theme-btn-zine",
    deskHex: "#c7b8df",
    paperHex: "#fbf9f3",
    inkHex: "#1f1826",
  },
]

const SHORTCUT_GROUPS: ReadonlyArray<{
  title: string
  items: ReadonlyArray<{ label: string; mac: string[]; win: string[] }>
}> = [
  {
    title: "Navigation & Workbench",
    items: [
      { label: "Quick Search & Command Palette", mac: ["⌘", "K"], win: ["Ctrl", "K"] },
      { label: "Toggle Looseleaf AI Copilot", mac: ["⌘", "J"], win: ["Ctrl", "J"] },
      { label: "Create New Document", mac: ["⌘", "N"], win: ["Ctrl", "N"] },
      { label: "Toggle Page ⇄ Edgeless Mode", mac: ["⌥", "S"], win: ["Alt", "S"] },
      { label: "Toggle Order-Pad Sidebar", mac: ["⌘", "\\"], win: ["Ctrl", "\\"] },
      { label: "Open Keyboard Shortcuts Sheet", mac: ["⌘", "/"], win: ["Ctrl", "/"] },
      { label: "Quick Shortcuts Sheet (outside text)", mac: ["?"], win: ["?"] },
    ],
  },
  {
    title: "Editing & Page Mode",
    items: [
      { label: "Undo / Redo", mac: ["⌘", "Z"], win: ["Ctrl", "Z"] },
      { label: "Redo", mac: ["⌘", "⇧", "Z"], win: ["Ctrl", "Shift", "Z"] },
      { label: "Find & Replace in Page", mac: ["⌘", "F"], win: ["Ctrl", "F"] },
      { label: "Open Slash Block Menu", mac: ["/"], win: ["/"] },
      { label: "Insert Linked Doc or Date", mac: ["@"], win: ["@"] },
      { label: "Indent / Outdent List Item", mac: ["Tab"], win: ["Tab"] },
    ],
  },
  {
    title: "Edgeless Whiteboard Tools",
    items: [
      { label: "Select Pointer / Hand Pan", mac: ["V", "H"], win: ["V", "H"] },
      { label: "Note Card / Text / Shape", mac: ["N", "T", "S"], win: ["N", "T", "S"] },
      { label: "Smart Connector / Brush / Eraser", mac: ["C", "P", "E"], win: ["C", "P", "E"] },
      { label: "Mindmap / Frame Artboard", mac: ["M", "F"], win: ["M", "F"] },
      { label: "Group / Ungroup Elements", mac: ["⌘", "G"], win: ["Ctrl", "G"] },
      { label: "Duplicate Selected Elements", mac: ["⌘", "D"], win: ["Ctrl", "D"] },
    ],
  },
]

export function SettingsModal(): React.JSX.Element {
  const {
    activeWorkspace,
    templates,
    settingsOpen,
    setSettingsOpen,
    settingsInitialTab,
    updateSettings,
    updateWorkspaceMeta,
    upsertCustomPropertyDef,
    deleteCustomPropertyDef,
    exportWorkspaceArchive,
    openImportExport,
  } = useWorkspace()

  const [tab, setTab] = React.useState<SettingsTab>(settingsInitialTab)
  const [wsName, setWsName] = React.useState("")
  const [wsDesc, setWsDesc] = React.useState("")
  const [newPropName, setNewPropName] = React.useState("")
  const [newPropType, setNewPropType] = React.useState<CustomPropertyType>("text")

  const isMac = isMacPlatform()

  React.useEffect(() => {
    if (settingsOpen) {
      setTab(settingsInitialTab)
      setWsName(activeWorkspace?.meta.name ?? "")
      setWsDesc(activeWorkspace?.meta.description ?? "")
    }
  }, [settingsOpen, settingsInitialTab, activeWorkspace?.meta.name, activeWorkspace?.meta.description])

  if (!activeWorkspace) return <></>

  const s = activeWorkspace.settings

  const handleSaveWsMeta = async () => {
    if (!wsName.trim()) {
      toast.error("Workspace name cannot be empty")
      return
    }
    const updated = await updateWorkspaceMeta({
      ...activeWorkspace.meta,
      name: wsName.trim(),
      description: wsDesc.trim(),
    })
    if (updated) toast.success("Workspace details updated")
  }

  const handleAddProperty = async () => {
    const trimmed = newPropName.trim()
    if (!trimmed) return
    const def: CustomPropertyDef = {
      id: `prop-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 5)}`,
      name: trimmed,
      propertyType: newPropType,
      icon: null,
      order: activeWorkspace.customProperties.length,
    }
    const updated = await upsertCustomPropertyDef(def)
    if (updated) {
      setNewPropName("")
      toast.success(`Added workspace property "${trimmed}"`)
    }
  }

  return (
    <Dialog open={settingsOpen} onOpenChange={setSettingsOpen}>
      <DialogContent
        stock="paper"
        tilt={false}
        data-testid="settings-modal"
        className="max-h-[88dvh] max-w-3xl overflow-hidden p-5 sm:p-6"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Icon name="settings" size={22} className="text-ink-you" />
            <span>Workspace Settings</span>
          </DialogTitle>
          <DialogDescription>
            Customize your Looseleaf desk theme, stationery stock, editor typography, templates, and local backups.
          </DialogDescription>
        </DialogHeader>

        <Tabs
          value={tab}
          onValueChange={(v) => setTab(v as SettingsTab)}
          className="flex min-h-0 flex-1 flex-col"
        >
          <TabsList className="w-full flex-wrap justify-start">
            <TabsTrigger value="appearance" data-testid="settings-tab-appearance">
              <Icon name="sun" size={14} />
              <span>Appearance</span>
            </TabsTrigger>
            <TabsTrigger value="editor" data-testid="settings-tab-editor">
              <Icon name="pencil" size={14} />
              <span>Editor</span>
            </TabsTrigger>
            <TabsTrigger value="templates" data-testid="settings-tab-templates">
              <Icon name="clipboard" size={14} />
              <span>Templates</span>
            </TabsTrigger>
            <TabsTrigger value="workspace" data-testid="settings-tab-workspace">
              <Icon name="folder" size={14} />
              <span>Workspace</span>
            </TabsTrigger>
            <TabsTrigger value="shortcuts" data-testid="settings-tab-shortcuts">
              <Icon name="command" size={14} />
              <span>Shortcuts</span>
            </TabsTrigger>
            <TabsTrigger value="ai" data-testid="settings-tab-ai">
              <Icon name="sparkles" size={14} />
              <span>AI &amp; MCP</span>
            </TabsTrigger>
          </TabsList>

          <div className="mt-3 max-h-[58dvh] overflow-y-auto pr-1">
            {/* APPEARANCE TAB */}
            <TabsContent value="appearance" className="grid gap-5">
              {/* Theme Switcher */}
              <div className="grid gap-2">
                <h3 className="font-hand text-base font-bold text-ink">Desk Theme</h3>
                <div className="grid gap-2.5 sm:grid-cols-2">
                  {THEME_CARDS.map((card) => {
                    const active = s.theme === card.id
                    return (
                      <button
                        key={card.id}
                        type="button"
                        data-testid={card.testId}
                        onClick={() => void updateSettings({ theme: card.id })}
                        className={cn(
                          "flex items-start gap-3 rounded border-2 p-3 text-left transition-all",
                          active
                            ? "border-marker bg-hi-select/30 shadow-xs"
                            : "border-line-soft bg-slip/70 hover:border-ink",
                        )}
                      >
                        <div
                          className="flex size-10 shrink-0 items-center justify-center rounded border border-ink/25"
                          style={{ backgroundColor: card.deskHex }}
                        >
                          <div
                            className="flex size-6 items-center justify-center rounded-sm border border-ink/30"
                            style={{ backgroundColor: card.paperHex, color: card.inkHex }}
                          >
                            <Icon name={card.icon} size={13} />
                          </div>
                        </div>
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center justify-between gap-2">
                            <span className="font-hand text-sm font-bold text-ink">
                              {card.label}
                            </span>
                            {active && (
                              <Badge variant="default" size="sm">
                                Active
                              </Badge>
                            )}
                          </div>
                          <p className="text-xs text-ink-muted">{card.subtitle}</p>
                        </div>
                      </button>
                    )
                  })}
                </div>
              </div>

              {/* Paper Stock Picker (8 visual swatches) */}
              <div className="grid gap-2">
                <h3 className="font-hand text-base font-bold text-ink">Default Paper Stock</h3>
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                  {PAPER_STOCK_CHOICES.map((choice) => {
                    const active = s.paperStock === choice.stock
                    return (
                      <button
                        key={choice.stock}
                        type="button"
                        data-testid={`paper-stock-${choice.stock}`}
                        onClick={() => void updateSettings({ paperStock: choice.stock })}
                        className={cn(
                          "flex flex-col gap-1.5 rounded border-2 p-2 text-left transition-all",
                          active
                            ? "border-marker bg-hi-select/25"
                            : "border-line-soft bg-slip/60 hover:border-ink",
                        )}
                      >
                        <div
                          className="h-10 w-full rounded-sm border border-line"
                          style={{
                            backgroundColor: choice.swatchBg,
                            backgroundImage: choice.swatchPattern,
                            backgroundSize: choice.stock === "graph" ? "10px 10px" : choice.stock === "dot-grid" ? "8px 8px" : undefined,
                          }}
                        />
                        <span className="font-hand text-xs font-bold text-ink">{choice.label}</span>
                      </button>
                    )
                  })}
                </div>
              </div>

              {/* Density & Motion & Edgeless Background */}
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="grid gap-1.5">
                  <label className="font-hand text-sm font-bold text-ink">Interface Density</label>
                  <div className="flex gap-1.5">
                    {(["comfortable", "compact", "calm"] as Density[]).map((d) => (
                      <Button
                        key={d}
                        size="xs"
                        variant={s.density === d ? "default" : "outline"}
                        onClick={() => void updateSettings({ density: d })}
                        data-testid={`density-btn-${d}`}
                      >
                        {d.charAt(0).toUpperCase() + d.slice(1)}
                      </Button>
                    ))}
                  </div>
                  <p className="text-xs text-ink-muted">
                    Calm softens paper tilt &amp; wobble for focused reading.
                  </p>
                </div>

                <div className="grid gap-1.5">
                  <label className="font-hand text-sm font-bold text-ink">
                    Motion &amp; Hand-Drawn Boil
                  </label>
                  <div className="flex gap-1.5">
                    {(
                      [
                        { id: "system", label: "System" },
                        { id: "full", label: "Full Boil" },
                        { id: "reduce", label: "Reduced" },
                      ] as const
                    ).map((m) => (
                      <Button
                        key={m.id}
                        size="xs"
                        variant={s.reducedMotion === m.id ? "default" : "outline"}
                        onClick={() =>
                          void updateSettings({ reducedMotion: m.id as ReducedMotion })
                        }
                        data-testid={`motion-btn-${m.id}`}
                      >
                        {m.label}
                      </Button>
                    ))}
                  </div>
                </div>
              </div>

              <div className="grid gap-1.5">
                <label className="font-hand text-sm font-bold text-ink">
                  Default Edgeless Canvas Surface
                </label>
                <div className="flex flex-wrap gap-1.5">
                  {(
                    [
                      { id: "dotGrid", label: "Dot Grid" },
                      { id: "graph", label: "Graph Paper" },
                      { id: "blank", label: "Blank Sheet" },
                      { id: "desk", label: "Linen Desk" },
                    ] as const
                  ).map((bg) => (
                    <Button
                      key={bg.id}
                      size="xs"
                      variant={s.edgelessBackground === bg.id ? "default" : "outline"}
                      onClick={() =>
                        void updateSettings({ edgelessBackground: bg.id as EdgelessBackground })
                      }
                    >
                      {bg.label}
                    </Button>
                  ))}
                </div>
              </div>
            </TabsContent>

            {/* EDITOR TAB */}
            <TabsContent value="editor" className="grid gap-4">
              <div className="grid gap-4 sm:grid-cols-2">
                <div className="grid gap-1.5">
                  <label className="font-hand text-sm font-bold text-ink">Font Family</label>
                  <select
                    value={s.fontFamily}
                    onChange={(e) =>
                      void updateSettings({ fontFamily: e.target.value as FontFamily })
                    }
                    className="h-9 rounded border border-line bg-slip px-2.5 font-hand text-sm text-ink"
                    data-testid="select-font-family"
                  >
                    <option value="hand">Kevin Sans Hand (Looseleaf)</option>
                    <option value="script">Kevin Sans Script</option>
                    <option value="type">Kevin Sans Typewriter</option>
                    <option value="mono">IBM Plex Mono</option>
                    <option value="sans">Clean System Sans</option>
                    <option value="serif">Editorial Serif</option>
                  </select>
                </div>

                <div className="grid gap-1.5">
                  <div className="flex items-center justify-between">
                    <label className="font-hand text-sm font-bold text-ink">Editor Font Size</label>
                    <Badge variant="outline" size="sm">
                      {s.fontSize}px
                    </Badge>
                  </div>
                  <Slider
                    min={12}
                    max={24}
                    step={1}
                    value={[s.fontSize]}
                    onValueChange={([val]) => {
                      if (val !== undefined) void updateSettings({ fontSize: val })
                    }}
                    aria-label="Editor font size"
                  />
                </div>
              </div>

              <div className="grid gap-4 sm:grid-cols-2">
                <div className="grid gap-1.5">
                  <label className="font-hand text-sm font-bold text-ink">Default New Doc Mode</label>
                  <div className="flex gap-1.5">
                    {(["page", "edgeless", "ask"] as DefaultDocMode[]).map((m) => (
                      <Button
                        key={m}
                        size="xs"
                        variant={s.defaultDocMode === m ? "default" : "outline"}
                        onClick={() => void updateSettings({ defaultDocMode: m })}
                        data-testid={`default-mode-${m}`}
                      >
                        {m === "page" ? "Page" : m === "edgeless" ? "Edgeless" : "Ask Every Time"}
                      </Button>
                    ))}
                  </div>
                </div>

                <div className="grid gap-1.5">
                  <label className="font-hand text-sm font-bold text-ink">
                    Calendar First Day of Week
                  </label>
                  <div className="flex gap-1.5">
                    <Button
                      size="xs"
                      variant={s.calendarFirstDayOfWeek === 0 ? "default" : "outline"}
                      onClick={() => void updateSettings({ calendarFirstDayOfWeek: 0 })}
                    >
                      Sunday
                    </Button>
                    <Button
                      size="xs"
                      variant={s.calendarFirstDayOfWeek === 1 ? "default" : "outline"}
                      onClick={() => void updateSettings({ calendarFirstDayOfWeek: 1 })}
                    >
                      Monday
                    </Button>
                  </div>
                </div>
              </div>

              {/* Editor Switches */}
              <div className="grid gap-2.5 border-t border-line-soft pt-3">
                {(
                  [
                    {
                      key: "fullWidthDefault",
                      label: "Full-width pages by default",
                      desc: "Expand page sheets across the workbench width",
                    },
                    {
                      key: "displayDocInfo",
                      label: "Show Doc Info strip",
                      desc: "Display tags & custom properties below page titles",
                    },
                    {
                      key: "displayBacklinks",
                      label: "Show Bottom Backlinks section",
                      desc: "List incoming [[Wiki]] and embedded links at page footer",
                    },
                    {
                      key: "codeLineNumbers",
                      label: "Code block line numbers",
                      desc: "Show line numbers in fenced code blocks",
                    },
                    {
                      key: "autoTitleWithDate",
                      label: "Auto-title new docs with date",
                      desc: "Prefill blank document titles with today's date",
                    },
                    {
                      key: "spellcheck",
                      label: "Enable spellcheck",
                      desc: "Use native browser/OS offline spellcheck",
                    },
                  ] as const
                ).map((item) => (
                  <div
                    key={item.key}
                    className="flex items-center justify-between gap-3 rounded border border-line-soft/60 bg-slip/60 px-3 py-2"
                  >
                    <div>
                      <div className="font-hand text-sm font-bold text-ink">{item.label}</div>
                      <div className="text-xs text-ink-muted">{item.desc}</div>
                    </div>
                    <Switch
                      checked={Boolean(s[item.key])}
                      onCheckedChange={(checked) => void updateSettings({ [item.key]: checked })}
                    />
                  </div>
                ))}
              </div>
            </TabsContent>

            {/* TEMPLATES TAB */}
            <TabsContent value="templates" className="grid gap-4">
              <div className="grid gap-2">
                <label className="font-hand text-sm font-bold text-ink">
                  Default New Document Template
                </label>
                <p className="text-xs text-ink-muted">
                  Automatically applied whenever you create a new document.
                </p>
                <select
                  value={s.defaultDocTemplateId ?? ""}
                  onChange={(e) =>
                    void updateSettings({ defaultDocTemplateId: e.target.value || null })
                  }
                  className="h-9 rounded border border-line bg-slip px-2.5 font-hand text-sm text-ink"
                >
                  <option value="">None (Blank Page)</option>
                  {templates.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.title} ({t.primaryMode})
                    </option>
                  ))}
                </select>
              </div>

              <div className="grid gap-2">
                <label className="font-hand text-sm font-bold text-ink">
                  Default Daily Journal Template
                </label>
                <p className="text-xs text-ink-muted">
                  Applied whenever you click an empty day in Daily Journals or run Today&rsquo;s Journal.
                </p>
                <select
                  value={s.defaultJournalTemplateId ?? ""}
                  onChange={(e) =>
                    void updateSettings({ defaultJournalTemplateId: e.target.value || null })
                  }
                  className="h-9 rounded border border-line bg-slip px-2.5 font-hand text-sm text-ink"
                >
                  <option value="">None (Standard Daily Journal)</option>
                  {templates.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.title}
                    </option>
                  ))}
                </select>
              </div>
            </TabsContent>

            {/* WORKSPACE TAB */}
            <TabsContent value="workspace" className="grid gap-5">
              {/* Rename Workspace */}
              <div className="grid gap-2 rounded border border-line-soft bg-slip/60 p-3.5">
                <h3 className="font-hand text-base font-bold text-ink">Workspace Identity</h3>
                <div className="grid gap-2 sm:grid-cols-2">
                  <div className="grid gap-1">
                    <label className="text-xs font-bold text-ink-muted">Name</label>
                    <Input value={wsName} onChange={(e) => setWsName(e.target.value)} />
                  </div>
                  <div className="grid gap-1">
                    <label className="text-xs font-bold text-ink-muted">Description</label>
                    <Input value={wsDesc} onChange={(e) => setWsDesc(e.target.value)} />
                  </div>
                </div>
                <div>
                  <Button size="xs" onClick={() => void handleSaveWsMeta()}>
                    <Icon name="save" size={13} />
                    <span>Save Workspace Info</span>
                  </Button>
                </div>
              </div>

              {/* Custom Property Definitions Manager */}
              <div className="grid gap-2.5 rounded border border-line-soft bg-slip/60 p-3.5">
                <h3 className="font-hand text-base font-bold text-ink">
                  Custom Workspace Properties
                </h3>
                <p className="text-xs text-ink-muted">
                  Attach typed metadata fields to every document in this workspace and filter them in Collections.
                </p>

                <div className="flex flex-wrap items-center gap-2">
                  <Input
                    value={newPropName}
                    onChange={(e) => setNewPropName(e.target.value)}
                    placeholder="Property name (e.g., Owner, Sprint)…"
                    className="h-8 max-w-xs text-sm"
                    onKeyDown={(e) => {
                      if (e.key === "Enter") void handleAddProperty()
                    }}
                  />
                  <select
                    value={newPropType}
                    onChange={(e) => setNewPropType(e.target.value as CustomPropertyType)}
                    className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm"
                  >
                    <option value="text">Text</option>
                    <option value="number">Number</option>
                    <option value="checkbox">Checkbox</option>
                    <option value="date">Date</option>
                    <option value="tags">Tags</option>
                  </select>
                  <Button size="xs" onClick={() => void handleAddProperty()}>
                    <Icon name="plus" size={13} />
                    <span>Add Property</span>
                  </Button>
                </div>

                {activeWorkspace.customProperties.length === 0 ? (
                  <p className="text-xs text-ink-muted">No custom properties defined yet.</p>
                ) : (
                  <div className="flex flex-col gap-1.5">
                    {activeWorkspace.customProperties.map((prop) => (
                      <div
                        key={prop.id}
                        className="flex items-center justify-between rounded border border-line-soft bg-paper px-3 py-1.5 text-sm"
                      >
                        <div className="flex items-center gap-2">
                          <span className="font-hand font-bold text-ink">{prop.name}</span>
                          <Badge variant="outline" size="sm">
                            {prop.propertyType}
                          </Badge>
                        </div>
                        <button
                          type="button"
                          onClick={() => void deleteCustomPropertyDef(prop.id)}
                          className="rounded p-1 text-ink-muted hover:text-destructive"
                          aria-label={`Delete ${prop.name}`}
                        >
                          <Icon name="trash" size={14} />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Workspace Backup ZIP */}
              <div className="grid gap-2 rounded border border-line-soft bg-slip/60 p-3.5">
                <h3 className="font-hand text-base font-bold text-ink">Local Backup &amp; Restore</h3>
                <p className="text-xs text-ink-muted">
                  100% offline archive containing SQLite documents, databases, folders, collections, and blobs.
                </p>
                <div className="flex flex-wrap gap-2">
                  <Button size="sm" onClick={() => void exportWorkspaceArchive()}>
                    <Icon name="download" size={14} />
                    <span>Export Workspace ZIP Backup</span>
                  </Button>
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => {
                      setSettingsOpen(false)
                      openImportExport("import")
                    }}
                  >
                    <Icon name="upload" size={14} />
                    <span>Import Workspace ZIP Backup</span>
                  </Button>
                </div>
              </div>
            </TabsContent>

            {/* KEYBOARD SHORTCUTS TAB */}
            <TabsContent value="shortcuts" className="grid gap-4" data-testid="shortcuts-cheat-sheet">
              <div className="flex items-center justify-between">
                <p className="text-xs text-ink-muted">
                  Showing bindings for <strong>{isMac ? "macOS (⌘)" : "Windows / Linux (Ctrl)"}</strong>.
                </p>
              </div>
              {SHORTCUT_GROUPS.map((grp) => (
                <div key={grp.title} className="grid gap-1.5">
                  <h3 className="border-b border-line-soft pb-1 font-script text-xl font-bold text-ink">
                    {grp.title}
                  </h3>
                  {grp.items.map((item) => {
                    const keys = isMac ? item.mac : item.win
                    return (
                      <div
                        key={item.label}
                        className="flex items-center justify-between gap-2 rounded px-2 py-1.5 text-sm hover:bg-slip/70"
                      >
                        <span className="font-hand text-ink">{item.label}</span>
                        <div className="flex items-center gap-1">
                          {keys.map((k, i) => (
                            <Kbd key={i}>{k}</Kbd>
                          ))}
                        </div>
                      </div>
                    )
                  })}
                </div>
              ))}
            </TabsContent>

            {/* AI & MCP TAB */}
            <TabsContent value="ai" data-testid="settings-panel-ai">
              <AiSettingsTab />
            </TabsContent>
          </div>
        </Tabs>
      </DialogContent>
    </Dialog>
  )
}
