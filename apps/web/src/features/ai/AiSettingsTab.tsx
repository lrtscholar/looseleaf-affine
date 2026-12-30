import * as React from "react"
import { toast } from "sonner"

import { aiRpc } from "@/api/client"
import type {
  AiConfig,
  AiFeedbackEvent,
  AiProviderKind,
  AiStatus,
  DetectedProvider,
  ReindexStats,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Paper } from "@/components/ui/paper"
import { Switch } from "@/components/ui/switch"
import { cn } from "@/lib/utils"
import { formatRelativeDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

function splitCommandArgs(cmd: string): string[] {
  const tokens: string[] = []
  const re = /"([^"]*)"|'([^']*)'|(\S+)/g
  let match: RegExpExecArray | null
  while ((match = re.exec(cmd.trim())) !== null) {
    tokens.push(match[1] ?? match[2] ?? match[3])
  }
  return tokens
}

function buildMcpConfigJson(mcpCommand: string): string {
  const parts = splitCommandArgs(mcpCommand)
  const command = parts[0] || "la-mcp"
  const args = parts.slice(1)
  return JSON.stringify(
    {
      mcpServers: {
        "looseleaf-affine": {
          command,
          args,
        },
      },
    },
    null,
    2,
  )
}

export function AiSettingsTab(): React.JSX.Element {
  const { activeWorkspaceId } = useWorkspace()

  const [status, setStatus] = React.useState<AiStatus | null>(null)
  const [providers, setProviders] = React.useState<DetectedProvider[]>([])
  const [config, setConfig] = React.useState<AiConfig | null>(null)
  const [feedback, setFeedback] = React.useState<AiFeedbackEvent[]>([])
  const [loading, setLoading] = React.useState(true)
  const [error, setError] = React.useState<string | null>(null)
  const [scanning, setScanning] = React.useState(false)
  const [saving, setSaving] = React.useState(false)
  const [reindexing, setReindexing] = React.useState(false)
  const [lastReindex, setLastReindex] = React.useState<ReindexStats | null>(null)
  const [copiedMcp, setCopiedMcp] = React.useState(false)

  const loadData = React.useCallback(async () => {
    if (!activeWorkspaceId) return
    setLoading(true)
    setError(null)
    try {
      const [st, fb] = await Promise.all([
        aiRpc.getAiStatus(activeWorkspaceId),
        aiRpc.listAiFeedback(activeWorkspaceId, 20),
      ])
      setStatus(st)
      setProviders(st.providers)
      setConfig(st.activeConfig)
      setFeedback(fb)
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load AI status")
    } finally {
      setLoading(false)
    }
  }, [activeWorkspaceId])

  React.useEffect(() => {
    void loadData()
  }, [loadData])

  const handleScanProviders = async () => {
    setScanning(true)
    try {
      const found = await aiRpc.discoverLocalProviders()
      setProviders(found)
      const availableCount = found.filter((p) => p.available).length
      toast.success(`Scanned local servers: ${availableCount} available`)
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Provider scan failed")
    } finally {
      setScanning(false)
    }
  }

  const handleSaveConfig = async () => {
    if (!activeWorkspaceId || !config) return
    setSaving(true)
    try {
      const saved = await aiRpc.updateAiConfig(activeWorkspaceId, config)
      setConfig(saved)
      setStatus((prev) => (prev ? { ...prev, activeConfig: saved } : prev))
      toast.success("AI configuration saved locally")
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to save AI config")
    } finally {
      setSaving(false)
    }
  }

  const handleReindex = async () => {
    if (!activeWorkspaceId) return
    setReindexing(true)
    try {
      const stats = await aiRpc.reindexEmbeddings(activeWorkspaceId)
      setLastReindex(stats)
      setStatus((prev) =>
        prev
          ? {
              ...prev,
              indexedChunks: stats.chunksIndexed,
              indexedVectors: stats.vectorsStored,
            }
          : prev,
      )
      toast.success(
        `Reindexed ${stats.docsIndexed} docs (${stats.chunksIndexed} chunks, ${stats.vectorsStored} vectors)`,
      )
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Reindex failed")
    } finally {
      setReindexing(false)
    }
  }

  const mcpJson = React.useMemo(
    () => buildMcpConfigJson(status?.mcpCommand || "la-mcp"),
    [status?.mcpCommand],
  )

  const handleCopyMcp = async () => {
    try {
      await navigator.clipboard.writeText(mcpJson)
      setCopiedMcp(true)
      toast.success("Copied MCP config JSON")
      window.setTimeout(() => setCopiedMcp(false), 1800)
    } catch {
      toast.error("Could not copy to clipboard")
    }
  }

  if (loading && !status) {
    return (
      <div className="flex items-center gap-2 rounded border border-line-soft bg-slip/60 p-6 text-sm text-ink-soft">
        <Icon name="loader-circle" size={16} className="animate-spin text-ink-you" />
        <span>Inspecting local hardware &amp; AI engine…</span>
      </div>
    )
  }

  if (error && !status) {
    return (
      <div className="flex flex-col gap-2 rounded border border-destructive/60 bg-sticky-pink/35 p-4 text-sm text-ink">
        <div className="flex items-center gap-2 font-bold">
          <Icon name="triangle-alert" size={15} className="text-destructive" />
          <span>Unable to load local AI settings</span>
        </div>
        <p className="text-xs text-ink-soft">{error}</p>
        <div>
          <Button size="xs" variant="outline" onClick={() => void loadData()}>
            <Icon name="rotate-cw" size={13} />
            <span>Retry</span>
          </Button>
        </div>
      </div>
    )
  }

  const hw = status?.hardwareProfile

  return (
    <div className="grid gap-4" data-testid="ai-settings-panel">
      {/* 1. Hardware Profile & Recommended Local Model Stack */}
      {hw && (
        <Paper
          stock="slip"
          tilt={false}
          className="grid gap-2.5 border border-line-soft p-3.5"
          data-testid="ai-hardware-profile"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Icon name="sparkles" size={15} className="text-ink-you" />
              <h3 className="font-hand text-base font-bold text-ink">
                Hardware Profile &amp; Recommended Local Stack
              </h3>
            </div>
            <Badge variant="default" size="sm">
              {hw.recommendedTier}
            </Badge>
          </div>
          <div className="grid grid-cols-2 gap-2 text-xs sm:grid-cols-4">
            <div className="rounded border border-line-soft bg-paper px-2.5 py-1.5">
              <div className="font-type text-[10px] uppercase text-ink-muted">Platform</div>
              <div className="font-mono font-bold text-ink">
                {hw.os} / {hw.arch}
              </div>
            </div>
            <div className="rounded border border-line-soft bg-paper px-2.5 py-1.5">
              <div className="font-type text-[10px] uppercase text-ink-muted">CPU Cores</div>
              <div className="font-mono font-bold text-ink">{hw.cpuCores} cores</div>
            </div>
            <div className="rounded border border-line-soft bg-paper px-2.5 py-1.5">
              <div className="font-type text-[10px] uppercase text-ink-muted">System RAM</div>
              <div className="font-mono font-bold text-ink">{hw.totalRamGb.toFixed(1)} GB</div>
            </div>
            <div className="rounded border border-line-soft bg-paper px-2.5 py-1.5">
              <div className="font-type text-[10px] uppercase text-ink-muted">Privacy</div>
              <div className="font-hand font-bold text-ink-you">100% Offline</div>
            </div>
          </div>
          <div className="grid gap-1.5 rounded border border-dashed border-line-soft bg-paper/70 px-3 py-2 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-type text-[10px] uppercase text-ink-muted">Recommended LLM</span>
              <span className="font-mono text-ink">{hw.recommendedLlm}</span>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-type text-[10px] uppercase text-ink-muted">Embedder</span>
              <span className="font-mono text-ink">{hw.recommendedEmbedder}</span>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-type text-[10px] uppercase text-ink-muted">Reranker</span>
              <span className="font-mono text-ink">{hw.recommendedReranker}</span>
            </div>
          </div>
        </Paper>
      )}

      {/* 2. Local Inference Servers & Provider Config */}
      <div className="grid gap-3 rounded border border-line-soft bg-slip/70 p-3.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="font-hand text-base font-bold text-ink">Local Inference Providers</h3>
            <p className="text-xs text-ink-muted">
              Auto-detect Ollama, LM Studio, llama-server, or run zero-setup on the built-in offline engine.
            </p>
          </div>
          <Button
            size="xs"
            variant="outline"
            disabled={scanning}
            data-testid="ai-scan-providers"
            onClick={() => void handleScanProviders()}
          >
            <Icon name="rotate-cw" size={13} className={cn(scanning && "animate-spin")} />
            <span>Scan Local Servers</span>
          </Button>
        </div>

        <div className="grid gap-1.5">
          {providers.map((p) => (
            <div
              key={p.id}
              className="flex flex-wrap items-center justify-between gap-2 rounded border border-line-soft bg-paper px-3 py-2 text-xs"
            >
              <div className="flex min-w-0 items-center gap-2">
                <Icon
                  name={p.available ? "circle-check" : "circle-x"}
                  size={14}
                  className={p.available ? "shrink-0 text-ink-you" : "shrink-0 text-ink-muted"}
                />
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="font-hand text-sm font-bold text-ink">{p.name}</span>
                    <Badge variant={p.available ? "default" : "outline"} size="sm">
                      {p.available ? "Available" : "Offline"}
                    </Badge>
                    {p.latencyMs != null && (
                      <span className="font-mono text-[10px] text-ink-muted">
                        {p.latencyMs}ms
                      </span>
                    )}
                  </div>
                  <div className="truncate font-mono text-[10px] text-ink-muted">
                    {p.endpointUrl || "built-in local runtime"}
                    {p.models.length > 0 ? ` · ${p.models.slice(0, 3).join(", ")}` : ""}
                  </div>
                </div>
              </div>
              {config && (
                <Button
                  size="xs"
                  variant="ghost"
                  onClick={() =>
                    setConfig({
                      ...config,
                      providerKind: p.kind,
                      endpointUrl: p.endpointUrl,
                      modelName: p.models[0] || config.modelName,
                    })
                  }
                >
                  Use
                </Button>
              )}
            </div>
          ))}
        </div>

        {config && (
          <div className="grid gap-3 border-t border-line-soft pt-3">
            <div className="grid gap-2 sm:grid-cols-2">
              <div className="grid gap-1">
                <label className="text-xs font-bold text-ink-muted">Provider Mode</label>
                <select
                  value={config.providerKind}
                  onChange={(e) =>
                    setConfig({ ...config, providerKind: e.target.value as AiProviderKind })
                  }
                  className="h-8 rounded border border-line bg-paper px-2 font-hand text-sm text-ink"
                >
                  <option value="auto">Auto (Prefer Local Server → Built-in)</option>
                  <option value="localBuiltin">Built-in Offline Engine</option>
                  <option value="openaiCompat">OpenAI-Compatible Local Server</option>
                </select>
              </div>
              <div className="grid gap-1">
                <label className="text-xs font-bold text-ink-muted">Endpoint URL</label>
                <Input
                  value={config.endpointUrl}
                  onChange={(e) => setConfig({ ...config, endpointUrl: e.target.value })}
                  placeholder="http://127.0.0.1:11434/v1"
                  className="h-8 font-mono text-xs"
                />
              </div>
              <div className="grid gap-1">
                <label className="text-xs font-bold text-ink-muted">Chat / Agent Model</label>
                <Input
                  value={config.modelName}
                  onChange={(e) => setConfig({ ...config, modelName: e.target.value })}
                  className="h-8 font-mono text-xs"
                />
              </div>
              <div className="grid gap-1">
                <label className="text-xs font-bold text-ink-muted">Embedding Model</label>
                <Input
                  value={config.embedModelName}
                  onChange={(e) => setConfig({ ...config, embedModelName: e.target.value })}
                  className="h-8 font-mono text-xs"
                />
              </div>
              <div className="grid gap-1">
                <label className="text-xs font-bold text-ink-muted">
                  Temperature ({config.temperature.toFixed(2)})
                </label>
                <Input
                  type="number"
                  min={0}
                  max={2}
                  step={0.05}
                  value={config.temperature}
                  onChange={(e) =>
                    setConfig({
                      ...config,
                      temperature: Number.parseFloat(e.target.value) || 0,
                    })
                  }
                  className="h-8 font-mono text-xs"
                />
              </div>
              <div className="grid gap-1">
                <label className="text-xs font-bold text-ink-muted">Max RAG Chunks</label>
                <Input
                  type="number"
                  min={1}
                  max={24}
                  step={1}
                  value={config.maxRagChunks}
                  onChange={(e) =>
                    setConfig({
                      ...config,
                      maxRagChunks: Number.parseInt(e.target.value, 10) || 6,
                    })
                  }
                  className="h-8 font-mono text-xs"
                />
              </div>
            </div>

            <div className="grid gap-2 sm:grid-cols-2">
              <div className="flex items-center justify-between rounded border border-line-soft bg-paper px-3 py-2">
                <div>
                  <div className="font-hand text-xs font-bold text-ink">Link Graph Boost</div>
                  <div className="text-[11px] text-ink-muted">Boost backlinked notes in RRF</div>
                </div>
                <Switch
                  checked={config.enableLinkGraphBoost}
                  onCheckedChange={(checked) =>
                    setConfig({ ...config, enableLinkGraphBoost: checked })
                  }
                />
              </div>
              <div className="flex items-center justify-between rounded border border-line-soft bg-paper px-3 py-2">
                <div>
                  <div className="font-hand text-xs font-bold text-ink">Feedback Memory</div>
                  <div className="text-[11px] text-ink-muted">Reuse local thumbs-up/down cues</div>
                </div>
                <Switch
                  checked={config.enableFeedbackMemory}
                  onCheckedChange={(checked) =>
                    setConfig({ ...config, enableFeedbackMemory: checked })
                  }
                />
              </div>
            </div>

            <div>
              <Button
                size="xs"
                disabled={saving}
                data-testid="ai-save-config"
                onClick={() => void handleSaveConfig()}
              >
                <Icon name="save" size={13} />
                <span>Save AI Config</span>
              </Button>
            </div>
          </div>
        )}
      </div>

      {/* 3. Hybrid RAG Index */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded border border-line-soft bg-slip/70 p-3.5">
        <div className="grid gap-1">
          <h3 className="font-hand text-base font-bold text-ink">Hybrid RAG Index</h3>
          <div className="flex flex-wrap items-center gap-2 font-mono text-xs text-ink-soft">
            <span>
              <strong className="text-ink">{status?.indexedChunks ?? 0}</strong> chunks
            </span>
            <span>·</span>
            <span>
              <strong className="text-ink">{status?.indexedVectors ?? 0}</strong> 256-d INT8 vectors
            </span>
            <span>·</span>
            <span>
              <strong className="text-ink">{feedback.length || status?.feedbackCount || 0}</strong>{" "}
              feedback events
            </span>
          </div>
          {lastReindex && (
            <div className="font-type text-[11px] text-ink-you">
              Last reindex: {lastReindex.docsIndexed} docs, {lastReindex.chunksIndexed} chunks,{" "}
              {lastReindex.vectorsStored} vectors ({lastReindex.dims}-d)
            </div>
          )}
        </div>
        <Button
          size="sm"
          disabled={reindexing}
          data-testid="ai-reindex-btn"
          onClick={() => void handleReindex()}
        >
          <Icon name="rotate-cw" size={14} className={cn(reindexing && "animate-spin")} />
          <span>Reindex Workspace</span>
        </Button>
      </div>

      {/* 4. Local Feedback Memory */}
      <div className="grid gap-2 rounded border border-line-soft bg-slip/70 p-3.5">
        <div className="flex items-center justify-between gap-2">
          <h3 className="font-hand text-base font-bold text-ink">Local Feedback Memory</h3>
          <Badge variant="outline" size="sm">
            {feedback.length} recent
          </Badge>
        </div>
        {feedback.length === 0 ? (
          <p className="text-xs text-ink-muted">
            No feedback saved yet. Rate an AI answer or action in Copilot to tune local retrieval.
          </p>
        ) : (
          <div className="flex max-h-52 flex-col gap-1.5 overflow-y-auto pr-0.5">
            {feedback.map((item) => (
              <div
                key={item.id}
                className="flex flex-col gap-1 rounded border border-line-soft bg-paper px-3 py-2 text-xs"
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5">
                    <Badge
                      variant={item.rating === "up" ? "default" : "destructive"}
                      size="sm"
                      className="gap-1"
                    >
                      <Icon
                        name={item.rating === "up" ? "arrow-up" : "arrow-down"}
                        size={10}
                      />
                      <span>{item.rating === "up" ? "Up" : "Down"}</span>
                    </Badge>
                    {item.reasonTag && (
                      <Badge variant="outline" size="sm">
                        {item.reasonTag}
                      </Badge>
                    )}
                  </div>
                  <span className="font-mono text-[10px] text-ink-muted">
                    {formatRelativeDate(item.createdAt)}
                  </span>
                </div>
                <div className="truncate font-hand font-bold text-ink">{item.prompt}</div>
                <div className="line-clamp-1 text-[11px] text-ink-soft">{item.outputSummary}</div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* 5. Copyable MCP Server Config */}
      <div className="grid gap-2 rounded border border-line-soft bg-slip/70 p-3.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Icon name="terminal" size={15} className="text-ink-you" />
            <h3 className="font-hand text-base font-bold text-ink">
              MCP Server (la-mcp) Config
            </h3>
          </div>
          <Button size="xs" variant="outline" onClick={() => void handleCopyMcp()}>
            <Icon name={copiedMcp ? "check" : "copy"} size={13} />
            <span>{copiedMcp ? "Copied" : "Copy JSON"}</span>
          </Button>
        </div>
        <p className="text-xs text-ink-muted">
          Drop this snippet into Claude Desktop, Gemini CLI, or Antigravity to query your local
          Looseleaf workspace over stdio JSON-RPC.
        </p>
        <pre
          data-testid="ai-mcp-config"
          className="overflow-x-auto rounded border border-line bg-paper p-3 font-mono text-xs text-ink"
        >
          <code>{mcpJson}</code>
        </pre>
      </div>
    </div>
  )
}
