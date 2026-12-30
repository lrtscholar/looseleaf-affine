import * as React from "react"
import { toast } from "sonner"

import { rpcExpect } from "@/api/client"
import type { EdgelessElement, ImportFormat, MindmapLayout, MindmapNode, MindmapStyle } from "@/api/types"
import { Button } from "@/components/ui/button"
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { cn } from "@/lib/utils"
import { bytesToBase64 } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

type ImportSourceKind = "markdown" | "html" | "json" | "zip" | "mindmap"

function makeNodeId(): string {
  return `mm-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`
}

/**
 * Parses an indented text / Markdown bullet outline into a hierarchical `MindmapNode` tree.
 */
function parseOutlineToMindmap(raw: string, fallbackTitle = "Mindmap"): MindmapNode {
  const lines = raw
    .split(/\r?\n/)
    .map((line) => line.replace(/\t/g, "  "))
    .filter((line) => line.trim().length > 0)

  if (lines.length === 0) {
    return {
      id: makeNodeId(),
      text: fallbackTitle,
      collapsed: false,
      color: null,
      children: [],
    }
  }

  const parsed = lines.map((line) => {
    const headingMatch = /^(#{1,6})\s+(.*)$/.exec(line.trim())
    if (headingMatch) {
      return { depth: headingMatch[1].length - 1, text: headingMatch[2].trim() }
    }
    const leadingSpaces = line.length - line.trimStart().length
    const stripped = line.trim().replace(/^[-*+]\s+|^\d+[.)]\s+/, "").trim()
    return { depth: Math.floor(leadingSpaces / 2), text: stripped || "Topic" }
  })

  const minDepth = Math.min(...parsed.map((p) => p.depth))
  const normalized = parsed.map((p) => ({ depth: p.depth - minDepth, text: p.text }))

  const topCount = normalized.filter((n) => n.depth === 0).length
  const root: MindmapNode =
    topCount === 1
      ? { id: makeNodeId(), text: normalized[0].text, collapsed: false, color: null, children: [] }
      : { id: makeNodeId(), text: fallbackTitle, collapsed: false, color: null, children: [] }

  const startIndex = topCount === 1 ? 1 : 0
  const stack: Array<{ depth: number; node: MindmapNode }> = [{ depth: -1, node: root }]
  if (topCount === 1) {
    stack[0] = { depth: 0, node: root }
  }

  for (let i = startIndex; i < normalized.length; i++) {
    const item = normalized[i]
    const node: MindmapNode = {
      id: makeNodeId(),
      text: item.text,
      collapsed: false,
      color: null,
      children: [],
    }
    while (stack.length > 1 && stack[stack.length - 1].depth >= item.depth) {
      stack.pop()
    }
    stack[stack.length - 1].node.children.push(node)
    stack.push({ depth: item.depth, node })
  }

  return root
}

interface XMindTopicJson {
  id?: string
  title?: string
  children?: { attached?: XMindTopicJson[] }
}

function xmindTopicToNode(topic: XMindTopicJson): MindmapNode {
  const attached = topic.children?.attached ?? []
  return {
    id: topic.id || makeNodeId(),
    text: topic.title?.trim() || "Topic",
    collapsed: false,
    color: null,
    children: attached.map(xmindTopicToNode),
  }
}

/**
 * Extracts `content.json` or `content.xml` from an `.xmind` ZIP file entirely offline in-browser
 * using standard ZIP local-header scanning + Web `DecompressionStream("deflate-raw")`.
 */
async function extractXmindToMindmap(buffer: ArrayBuffer, fallbackTitle: string): Promise<MindmapNode> {
  const bytes = new Uint8Array(buffer)
  const view = new DataView(buffer)
  const decoder = new TextDecoder("utf-8")

  const readEntry = async (targetNames: string[]): Promise<string | null> => {
    let offset = 0
    while (offset + 30 <= bytes.length) {
      const sig = view.getUint32(offset, true)
      if (sig !== 0x04034b50) break
      const method = view.getUint16(offset + 8, true)
      const compSize = view.getUint32(offset + 18, true)
      const nameLen = view.getUint16(offset + 26, true)
      const extraLen = view.getUint16(offset + 28, true)
      const nameStart = offset + 30
      const name = decoder.decode(bytes.subarray(nameStart, nameStart + nameLen))
      const dataStart = nameStart + nameLen + extraLen
      const dataEnd = dataStart + compSize
      if (dataEnd > bytes.length) break

      if (targetNames.includes(name)) {
        const compressed = bytes.subarray(dataStart, dataEnd)
        if (method === 0) {
          return decoder.decode(compressed)
        }
        if (method === 8 && typeof DecompressionStream !== "undefined") {
          const ds = new DecompressionStream("deflate-raw")
          const writer = ds.writable.getWriter()
          await writer.write(new Uint8Array(compressed))
          await writer.close()
          const outBuf = await new Response(ds.readable).arrayBuffer()
          return decoder.decode(outBuf)
        }
      }
      offset = dataEnd
    }
    return null
  }

  const jsonText = await readEntry(["content.json"])
  if (jsonText) {
    const sheets = JSON.parse(jsonText) as Array<{ rootTopic?: XMindTopicJson }>
    if (Array.isArray(sheets) && sheets[0]?.rootTopic) {
      return xmindTopicToNode(sheets[0].rootTopic)
    }
  }

  const xmlText = await readEntry(["content.xml"])
  if (xmlText && typeof DOMParser !== "undefined") {
    const xmlDoc = new DOMParser().parseFromString(xmlText, "application/xml")
    const rootTopic = xmlDoc.querySelector("sheet > topic") ?? xmlDoc.querySelector("topic")
    if (rootTopic) {
      const convertXml = (el: Element): MindmapNode => {
        const titleEl = Array.from(el.children).find((c) => c.tagName === "title")
        const childrenEl = Array.from(el.children).find((c) => c.tagName === "children")
        const topicsEl = childrenEl
          ? Array.from(childrenEl.children).find((c) => c.tagName === "topics")
          : null
        const subTopics = topicsEl
          ? Array.from(topicsEl.children).filter((c) => c.tagName === "topic")
          : []
        return {
          id: el.getAttribute("id") || makeNodeId(),
          text: titleEl?.textContent?.trim() || "Topic",
          collapsed: false,
          color: null,
          children: subTopics.map(convertXml),
        }
      }
      return convertXml(rootTopic)
    }
  }

  // Fallback: treat as plain text outline if it wasn't a standard zip
  const rawText = decoder.decode(bytes)
  return parseOutlineToMindmap(rawText, fallbackTitle)
}

export function ImportExportDialog(): React.JSX.Element {
  const {
    activeWorkspaceId,
    activeWorkspace,
    activeDocId,
    activeDocBundle,
    importExportOpen,
    setImportExportOpen,
    importExportMode,
    openDoc,
    onDocMutated,
    loadDocBundle,
    selectWorkspace,
    refreshWorkspace,
    createDoc,
    exportDocFile,
    exportWorkspaceArchive,
  } = useWorkspace()

  const [tab, setTab] = React.useState<"import" | "export">(importExportMode)
  const [sourceKind, setSourceKind] = React.useState<ImportSourceKind>("markdown")
  const [pasteText, setPasteText] = React.useState("")
  const [filename, setFilename] = React.useState("")
  const [workspaceImportName, setWorkspaceImportName] = React.useState("")
  const [mindmapLayout, setMindmapLayout] = React.useState<MindmapLayout>("balanced")
  const [mindmapStyle, setMindmapStyle] = React.useState<MindmapStyle>("one")
  const [addToActiveDoc, setAddToActiveDoc] = React.useState(false)
  const [busy, setBusy] = React.useState(false)
  const [pendingZipBase64, setPendingZipBase64] = React.useState<string | null>(null)
  const [pendingXmindBuffer, setPendingXmindBuffer] = React.useState<ArrayBuffer | null>(null)

  React.useEffect(() => {
    if (importExportOpen) {
      setTab(importExportMode)
    } else {
      setPasteText("")
      setFilename("")
      setPendingZipBase64(null)
      setPendingXmindBuffer(null)
      setBusy(false)
    }
  }, [importExportOpen, importExportMode])

  const handleFileChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0]
    if (!file) return
    setFilename(file.name)
    const lower = file.name.toLowerCase()

    if (lower.endsWith(".zip")) {
      setSourceKind("zip")
      const buf = new Uint8Array(await file.arrayBuffer())
      setPendingZipBase64(bytesToBase64(buf))
      setWorkspaceImportName(file.name.replace(/\.la-archive\.zip$|\.zip$/i, ""))
      toast.info(`Loaded workspace archive "${file.name}"`)
      return
    }

    if (lower.endsWith(".xmind")) {
      setSourceKind("mindmap")
      const buf = await file.arrayBuffer()
      setPendingXmindBuffer(buf)
      setPasteText(`Loaded XMind archive: ${file.name}`)
      toast.info(`Loaded XMind file "${file.name}"`)
      return
    }

    const text = await file.text()
    setPasteText(text)
    if (lower.endsWith(".json")) {
      setSourceKind("json")
    } else if (lower.endsWith(".html") || lower.endsWith(".htm")) {
      setSourceKind("html")
    } else if (sourceKind !== "mindmap") {
      setSourceKind("markdown")
    }
  }

  const runImport = async () => {
    if (!activeWorkspaceId) return
    setBusy(true)
    try {
      if (sourceKind === "zip") {
        if (!pendingZipBase64) {
          toast.error("Choose a .zip workspace backup file first")
          return
        }
        const res = await rpcExpect(
          {
            op: "importWorkspaceZip",
            params: {
              archiveBase64: pendingZipBase64,
              workspaceName: workspaceImportName.trim() || null,
            },
          },
          "importedWorkspace",
        )
        toast.success(
          `Imported workspace "${res.value.workspace.meta.name}" (${res.value.docCount} docs)`,
        )
        setImportExportOpen(false)
        await selectWorkspace(res.value.workspace.id)
        return
      }

      if (sourceKind === "mindmap") {
        const title = filename.replace(/\.xmind$|\.md$|\.txt$/i, "") || "Imported Mindmap"
        const root = pendingXmindBuffer
          ? await extractXmindToMindmap(pendingXmindBuffer, title)
          : parseOutlineToMindmap(pasteText, title)

        let targetDocId = addToActiveDoc && activeDocId ? activeDocId : null
        if (!targetDocId) {
          const created = await createDoc({ title: root.text || title, mode: "edgeless" })
          if (!created) return
          targetDocId = created.id
        }

        const now = new Date().toISOString()
        const elementId = `mm-el-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`
        const element: EdgelessElement = {
          id: elementId,
          xywh: { x: 120, y: 120, w: 640, h: 400 },
          rotate: 0,
          zIndex: 10,
          locked: false,
          opacity: 1,
          groupId: null,
          frameId: null,
          kind: {
            type: "mindmap",
            layout: mindmapLayout,
            style: mindmapStyle,
            root,
          },
          createdAt: now,
          updatedAt: now,
        }

        await rpcExpect(
          {
            op: "upsertElement",
            params: { workspaceId: activeWorkspaceId, docId: targetDocId, element },
          },
          "element",
        )
        await rpcExpect(
          {
            op: "autoLayoutMindmap",
            params: { workspaceId: activeWorkspaceId, docId: targetDocId, elementId },
          },
          "element",
        )
        await loadDocBundle(targetDocId, { force: true })
        openDoc(targetDocId, { mode: "edgeless", focusElementId: elementId })
        toast.success(`Imported Mindmap "${root.text}"`)
        setImportExportOpen(false)
        return
      }

      // Markdown / HTML / JSON snapshot via Rust importDoc RPC
      if (!pasteText.trim()) {
        toast.error("Paste content or pick a file to import")
        return
      }
      const format: ImportFormat = sourceKind
      const defaultName =
        format === "json"
          ? "imported.leafdoc.json"
          : format === "html"
            ? "imported.html"
            : "imported.md"
      const res = await rpcExpect(
        {
          op: "importDoc",
          params: {
            workspaceId: activeWorkspaceId,
            format,
            filename: filename || defaultName,
            content: pasteText,
            folderId: null,
          },
        },
        "importedDoc",
      )
      onDocMutated(res.value.doc)
      await refreshWorkspace()
      openDoc(res.value.doc.id)
      toast.success(`Imported "${res.value.doc.meta.title}"`)
      setImportExportOpen(false)
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Import failed")
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog open={importExportOpen} onOpenChange={setImportExportOpen}>
      <DialogContent
        stock="paper"
        tilt={false}
        data-testid="import-export-dialog"
        className="max-w-xl"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Icon name="save" size={20} className="text-ink-you" />
            <span>Import &amp; Export</span>
          </DialogTitle>
          <DialogDescription>
            100% local-first data portability — Markdown, HTML, JSON snapshots, SVG, Mindmaps, and ZIP backups.
          </DialogDescription>
        </DialogHeader>

        <Tabs value={tab} onValueChange={(v) => setTab(v as "import" | "export")}>
          <TabsList>
            <TabsTrigger value="import" data-testid="tab-import">
              <Icon name="upload" size={14} />
              <span>Import</span>
            </TabsTrigger>
            <TabsTrigger value="export" data-testid="tab-export">
              <Icon name="download" size={14} />
              <span>Export</span>
            </TabsTrigger>
          </TabsList>

          <TabsContent value="import" className="mt-3 grid gap-3">
            {/* Source format selector */}
            <div className="flex flex-wrap gap-1.5">
              {(
                [
                  { id: "markdown", label: "Markdown (.md)", icon: "file-text" },
                  { id: "html", label: "HTML (.html)", icon: "file-code" },
                  { id: "json", label: "Snapshot (.json)", icon: "clipboard" },
                  { id: "mindmap", label: "Outline / .xmind", icon: "git-branch" },
                  { id: "zip", label: "Workspace (.zip)", icon: "archive" },
                ] as const
              ).map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSourceKind(item.id)}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded border px-2.5 py-1.5 font-hand text-sm font-bold transition-colors",
                    sourceKind === item.id
                      ? "ll-swipe border-ink text-ink"
                      : "border-line-soft text-ink-soft hover:bg-paper-shade",
                  )}
                >
                  <Icon name={item.icon} size={14} />
                  <span>{item.label}</span>
                </button>
              ))}
            </div>

            {/* File upload drop area */}
            <label className="flex cursor-pointer flex-col items-center justify-center gap-1.5 rounded border-2 border-dashed border-line bg-slip/60 px-4 py-5 text-center transition-colors hover:bg-hi-select/20">
              <Icon name="upload" size={22} className="text-ink-you" />
              <span className="font-hand text-sm font-bold text-ink">
                {filename ? `Selected: ${filename}` : "Click to choose a local file"}
              </span>
              <span className="text-xs text-ink-muted">
                {sourceKind === "zip"
                  ? "Supports .la-archive.zip / .zip workspace archives"
                  : sourceKind === "mindmap"
                    ? "Supports .xmind archives or indented .md / .txt outlines"
                    : "Supports .md, .html, .leafdoc.json"}
              </span>
              <input
                type="file"
                accept=".md,.markdown,.txt,.html,.htm,.json,.zip,.xmind"
                onChange={(e) => void handleFileChange(e)}
                className="sr-only"
                data-testid="import-file-input"
              />
            </label>

            {sourceKind === "zip" ? (
              <div className="grid gap-1.5">
                <label className="font-hand text-sm font-bold text-ink">
                  Imported Workspace Name (optional)
                </label>
                <Input
                  value={workspaceImportName}
                  onChange={(e) => setWorkspaceImportName(e.target.value)}
                  placeholder="Restored Studio"
                />
              </div>
            ) : (
              <>
                <div className="grid gap-1.5">
                  <label className="font-hand text-sm font-bold text-ink">
                    {sourceKind === "mindmap"
                      ? "Or paste an indented outline"
                      : `Or paste ${sourceKind.toUpperCase()} content`}
                  </label>
                  <textarea
                    rows={6}
                    value={pasteText}
                    onChange={(e) => {
                      setPendingXmindBuffer(null)
                      setPasteText(e.target.value)
                    }}
                    placeholder={
                      sourceKind === "mindmap"
                        ? "Product Roadmap\n  - Q1 Research\n    - Interviews\n    - Prototypes\n  - Q2 Launch"
                        : sourceKind === "markdown"
                          ? "# My Notes\n\n- [ ] Sketch architecture\n- [x] Export offline"
                          : "Paste content here…"
                    }
                    className="w-full rounded border border-line bg-slip p-2.5 font-mono text-xs text-ink outline-none focus:border-focus"
                    data-testid="import-paste-textarea"
                  />
                </div>

                {sourceKind === "mindmap" && (
                  <div className="flex flex-wrap items-center gap-3 rounded bg-paper-shade/50 px-3 py-2 text-xs">
                    <label className="inline-flex items-center gap-1.5 font-hand font-bold">
                      <span>Layout:</span>
                      <select
                        value={mindmapLayout}
                        onChange={(e) => setMindmapLayout(e.target.value as MindmapLayout)}
                        className="rounded border border-line bg-slip px-2 py-0.5 font-hand"
                      >
                        <option value="balanced">Balanced</option>
                        <option value="right">Right</option>
                        <option value="left">Left</option>
                      </select>
                    </label>
                    <label className="inline-flex items-center gap-1.5 font-hand font-bold">
                      <span>Style:</span>
                      <select
                        value={mindmapStyle}
                        onChange={(e) => setMindmapStyle(e.target.value as MindmapStyle)}
                        className="rounded border border-line bg-slip px-2 py-0.5 font-hand"
                      >
                        <option value="one">Classic Ink</option>
                        <option value="two">Highlighter</option>
                        <option value="three">Blueprint</option>
                        <option value="four">Zine</option>
                      </select>
                    </label>
                    {activeDocId && (
                      <label className="inline-flex items-center gap-1.5 font-hand">
                        <input
                          type="checkbox"
                          checked={addToActiveDoc}
                          onChange={(e) => setAddToActiveDoc(e.target.checked)}
                        />
                        <span>Insert into current doc</span>
                      </label>
                    )}
                  </div>
                )}
              </>
            )}

            <div className="flex justify-end gap-2 pt-1">
              <Button variant="outline" size="sm" onClick={() => setImportExportOpen(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                disabled={busy}
                onClick={() => void runImport()}
                data-testid="btn-confirm-import"
              >
                <Icon name="upload" size={14} />
                <span>{busy ? "Importing…" : "Import Now"}</span>
              </Button>
            </div>
          </TabsContent>

          <TabsContent value="export" className="mt-3 grid gap-4">
            {/* Active Document Export */}
            <div className="grid gap-2">
              <div className="flex items-center justify-between">
                <h3 className="font-hand text-base font-bold text-ink">Current Document</h3>
                <span className="truncate text-xs text-ink-muted">
                  {activeDocBundle?.doc.meta.title ?? "No document open"}
                </span>
              </div>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!activeDocId}
                  onClick={() => activeDocId && void exportDocFile(activeDocId, "markdown")}
                  data-testid="export-btn-markdown"
                >
                  <Icon name="file-text" size={14} />
                  <span>Markdown (.md)</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!activeDocId}
                  onClick={() => activeDocId && void exportDocFile(activeDocId, "html")}
                  data-testid="export-btn-html"
                >
                  <Icon name="file-code" size={14} />
                  <span>Looseleaf HTML</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!activeDocId}
                  onClick={() => activeDocId && void exportDocFile(activeDocId, "json")}
                  data-testid="export-btn-json"
                >
                  <Icon name="clipboard" size={14} />
                  <span>JSON Snapshot</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!activeDocId}
                  onClick={() => activeDocId && void exportDocFile(activeDocId, "svg")}
                  data-testid="export-btn-svg"
                >
                  <Icon name="frame" size={14} />
                  <span>Edgeless SVG</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!activeDocId}
                  onClick={() => {
                    setImportExportOpen(false)
                    setTimeout(() => window.print(), 150)
                  }}
                  data-testid="export-btn-print"
                >
                  <Icon name="receipt" size={14} />
                  <span>Print / PDF</span>
                </Button>
              </div>
            </div>

            {/* Full Workspace Archive Export */}
            <div className="grid gap-2 border-t border-line-soft pt-3">
              <h3 className="font-hand text-base font-bold text-ink">Full Workspace Backup</h3>
              <p className="text-xs text-ink-muted">
                Exports every document, database, collection, tag, folder, comment, and binary blob in{" "}
                <strong>{activeWorkspace?.meta.name ?? "this workspace"}</strong> into a single portable{" "}
                <code>.la-archive.zip</code> file.
              </p>
              <div>
                <Button
                  size="sm"
                  onClick={() => void exportWorkspaceArchive()}
                  data-testid="export-btn-workspace-zip"
                >
                  <Icon name="archive" size={14} />
                  <span>Download Workspace ZIP Backup</span>
                </Button>
              </div>
            </div>
          </TabsContent>
        </Tabs>
      </DialogContent>
    </Dialog>
  )
}
