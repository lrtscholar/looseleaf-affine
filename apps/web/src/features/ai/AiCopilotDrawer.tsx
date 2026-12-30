import * as React from "react"
import { toast } from "sonner"

import { aiRpc, rpcExpect } from "@/api/client"
import type {
  AgentActionHint,
  AgentExecutionResult,
  HybridHit,
  RagAnswer,
  RagCitation,
  VerificationWarning,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon, type IconName } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { StickyNote, StickyNoteContent, StickyNoteFooter } from "@/components/ui/sticky-note"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { Textarea } from "@/components/ui/textarea"
import { AiFeedbackBar } from "@/features/ai/AiFeedbackBar"
import { cn } from "@/lib/utils"
import { useWorkspace } from "@/store/workspaceStore"

const QUICK_ACTIONS: ReadonlyArray<{
  hint: AgentActionHint
  label: string
  prompt: string
  icon: IconName
  requiresDoc?: boolean
}> = [
  {
    hint: "outlineToMindmap",
    label: "Outline → Mindmap",
    prompt: "Convert this document outline into a mindmap on the Edgeless canvas",
    icon: "git-branch",
    requiresDoc: true,
  },
  {
    hint: "outlineToSlides",
    label: "Outline → Slides",
    prompt: "Turn this document outline into presentation slide frames",
    icon: "file-text",
    requiresDoc: true,
  },
  {
    hint: "stickiesToKanban",
    label: "Stickies → Kanban",
    prompt: "Convert sticky notes on this canvas into a structured Kanban database",
    icon: "layout-dashboard",
    requiresDoc: true,
  },
  {
    hint: "stickiesToFrames",
    label: "Stickies → Frames",
    prompt: "Organize sticky notes into grouped presentation frames",
    icon: "frame",
    requiresDoc: true,
  },
  {
    hint: "nlToCollection",
    label: "NL → Collection",
    prompt: "Create a smart collection for architecture and design docs",
    icon: "table",
  },
  {
    hint: "autoTagAndLink",
    label: "Auto-Tag & Link",
    prompt: "Auto-tag and link related notes in this workspace",
    icon: "tag",
  },
  {
    hint: "verifyDatabase",
    label: "Verify Database",
    prompt: "Verify inline database fields, empty values, and consistency",
    icon: "shield-check",
    requiresDoc: true,
  },
  {
    hint: "marginReview",
    label: "Pencil Margin Review",
    prompt: "Review this document and add concise pencil margin notes",
    icon: "pencil",
    requiresDoc: true,
  },
]

function renderInlineSpans(
  line: string,
  citations: RagCitation[],
  onOpenCitation: (citation: RagCitation) => void,
  keyPrefix: string,
): React.ReactNode[] {
  const nodes: React.ReactNode[] = []
  const tokenRe = /(\[\d+\]|\*\*[^*]+\*\*|`[^`]+`)/g
  let lastIndex = 0
  let match: RegExpExecArray | null
  let part = 0

  while ((match = tokenRe.exec(line)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(line.slice(lastIndex, match.index))
    }
    const token = match[0]
    if (token.startsWith("[") && token.endsWith("]")) {
      const idx = Number.parseInt(token.slice(1, -1), 10)
      const citation = citations.find((c) => c.index === idx)
      if (citation) {
        nodes.push(
          <button
            key={`${keyPrefix}-cit-${part}`}
            type="button"
            title={`${citation.docTitle}: ${citation.snippet}`}
            aria-label={`Open citation ${citation.index}: ${citation.docTitle}`}
            onClick={() => onOpenCitation(citation)}
            className="mx-0.5 inline-flex items-center rounded border border-ink-you/55 bg-sticky-blue/70 px-1 py-0 align-baseline font-mono text-[10px] font-bold leading-4 text-ink-you transition-colors hover:bg-sticky-blue hover:text-ink"
          >
            [{citation.index}]
          </button>,
        )
      } else {
        nodes.push(token)
      }
    } else if (token.startsWith("**") && token.endsWith("**")) {
      nodes.push(
        <strong key={`${keyPrefix}-b-${part}`} className="font-bold text-ink">
          {token.slice(2, -2)}
        </strong>,
      )
    } else if (token.startsWith("`") && token.endsWith("`")) {
      nodes.push(
        <code
          key={`${keyPrefix}-c-${part}`}
          className="rounded border border-line-soft bg-paper-shade px-1 py-0.5 font-mono text-[11px] text-ink"
        >
          {token.slice(1, -1)}
        </code>,
      )
    }
    lastIndex = match.index + token.length
    part += 1
  }

  if (lastIndex < line.length) {
    nodes.push(line.slice(lastIndex))
  }
  return nodes
}

function GroundedAnswerMarkdown({
  markdown,
  citations,
  onOpenCitation,
}: {
  markdown: string
  citations: RagCitation[]
  onOpenCitation: (citation: RagCitation) => void
}): React.JSX.Element {
  const lines = markdown.split(/\r?\n/)
  return (
    <div className="flex flex-col gap-1.5 font-hand text-sm leading-relaxed text-ink">
      {lines.map((rawLine, i) => {
        const line = rawLine.trim()
        if (!line) return <div key={i} className="h-1" />
        if (line.startsWith("### ")) {
          return (
            <h4 key={i} className="mt-1 font-script text-lg font-bold text-ink-you">
              {renderInlineSpans(line.slice(4), citations, onOpenCitation, `l${i}`)}
            </h4>
          )
        }
        if (line.startsWith("## ") || line.startsWith("# ")) {
          const text = line.replace(/^#+\s+/, "")
          return (
            <h3 key={i} className="mt-1 font-script text-xl font-bold text-ink-you">
              {renderInlineSpans(text, citations, onOpenCitation, `l${i}`)}
            </h3>
          )
        }
        if (/^[-*]\s+/.test(line)) {
          return (
            <div key={i} className="flex items-start gap-1.5 pl-1">
              <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-ink-you" aria-hidden="true" />
              <span className="min-w-0 flex-1">
                {renderInlineSpans(line.replace(/^[-*]\s+/, ""), citations, onOpenCitation, `l${i}`)}
              </span>
            </div>
          )
        }
        return (
          <p key={i} className="break-words">
            {renderInlineSpans(line, citations, onOpenCitation, `l${i}`)}
          </p>
        )
      })}
    </div>
  )
}

function WarningMarker({ warning }: { warning: VerificationWarning }): React.JSX.Element {
  const tone =
    warning.severity === "error"
      ? {
          icon: "circle-alert" as IconName,
          wrap: "border-destructive/60 bg-sticky-pink/40",
          label: "text-destructive",
        }
      : warning.severity === "warning"
        ? {
            icon: "triangle-alert" as IconName,
            wrap: "border-marker/60 bg-sticky-orange/35",
            label: "text-marker",
          }
        : {
            icon: "info" as IconName,
            wrap: "border-ink-you/45 bg-sticky-blue/35",
            label: "text-ink-you",
          }

  return (
    <div className={cn("flex flex-col gap-0.5 rounded border-l-4 px-2.5 py-1.5 text-xs", tone.wrap)}>
      <div className="flex items-start gap-1.5">
        <Icon name={tone.icon} size={13} className={cn("mt-0.5 shrink-0", tone.label)} />
        <div className="min-w-0 flex-1">
          <span className="font-hand font-bold text-ink">{warning.message}</span>
          {warning.field && (
            <span className="ml-1.5 rounded bg-paper/70 px-1 font-mono text-[10px] text-ink-muted">
              {warning.field}
            </span>
          )}
        </div>
      </div>
      {warning.suggestedFix && (
        <div className="pl-5 font-type text-[11px] text-ink-soft">
          Fix: {warning.suggestedFix}
        </div>
      )}
    </div>
  )
}

function HybridHitRow({
  hit,
  onOpenDoc,
}: {
  hit: HybridHit
  onOpenDoc: (docId: string) => void
}): React.JSX.Element {
  return (
    <button
      type="button"
      onClick={() => onOpenDoc(hit.docId)}
      className="flex flex-col gap-1 rounded border border-line-soft bg-paper/80 p-2 text-left transition-colors hover:border-ink-you"
    >
      <div className="flex items-center justify-between gap-2">
        <span className="truncate font-hand text-xs font-bold text-ink">{hit.docTitle}</span>
        <Badge variant="outline" size="sm" className="shrink-0 font-mono text-[10px]">
          {hit.sourceKind}
        </Badge>
      </div>
      <p className="line-clamp-2 text-[11px] text-ink-soft">{hit.snippet}</p>
      <div className="flex flex-wrap gap-1.5 font-mono text-[10px] text-ink-muted">
        <span>fts:{hit.ftsRank != null ? `#${hit.ftsRank}` : "—"}</span>
        <span>vec:{hit.vecScore != null ? hit.vecScore.toFixed(2) : "—"}</span>
        <span>graph:{hit.graphBoost != null ? hit.graphBoost.toFixed(2) : "—"}</span>
        <span className="text-ink-you">rrf:{hit.rrfScore.toFixed(3)}</span>
        <span>re:{hit.rerankScore.toFixed(2)}</span>
      </div>
    </button>
  )
}

export function AiCopilotDrawer(): React.JSX.Element | null {
  const {
    activeWorkspaceId,
    activeDocId,
    activeDocBundle,
    aiCopilotOpen,
    setAiCopilotOpen,
    openDoc,
    openSettings,
    refreshWorkspace,
    loadDocBundle,
  } = useWorkspace()

  const [tab, setTab] = React.useState<"ask" | "actions">("ask")
  const [scope, setScope] = React.useState<"all" | "doc">("all")

  // RAG State
  const [ragQuery, setRagQuery] = React.useState("")
  const [ragLoading, setRagLoading] = React.useState(false)
  const [ragError, setRagError] = React.useState<string | null>(null)
  const [ragAnswer, setRagAnswer] = React.useState<RagAnswer | null>(null)
  const [lastRagPrompt, setLastRagPrompt] = React.useState("")
  const [showHybridSources, setShowHybridSources] = React.useState(false)

  // Agent State
  const [agentPrompt, setAgentPrompt] = React.useState("")
  const [agentLoading, setAgentLoading] = React.useState(false)
  const [agentError, setAgentError] = React.useState<string | null>(null)
  const [agentResult, setAgentResult] = React.useState<AgentExecutionResult | null>(null)
  const [pendingRequest, setPendingRequest] = React.useState<{
    prompt: string
    actionHint: AgentActionHint
  } | null>(null)
  const [lastAgentPrompt, setLastAgentPrompt] = React.useState("")
  const [undoBusy, setUndoBusy] = React.useState(false)
  const [undoneInteractionId, setUndoneInteractionId] = React.useState<string | null>(null)

  React.useEffect(() => {
    if (!activeDocId && scope === "doc") {
      setScope("all")
    }
  }, [activeDocId, scope])

  if (!aiCopilotOpen || !activeWorkspaceId) return null

  const activeDocTitle = activeDocBundle?.doc.meta.title ?? null

  const handleOpenCitation = (citation: RagCitation) => {
    openDoc(citation.docId, { openIn: "peek" })
  }

  const runRag = async (overrideQuery?: string) => {
    const q = (overrideQuery ?? ragQuery).trim()
    if (!q) return
    setRagLoading(true)
    setRagError(null)
    setLastRagPrompt(q)
    try {
      const answer = await aiRpc.hybridRagQuery({
        workspaceId: activeWorkspaceId,
        query: q,
        scopeDocId: scope === "doc" && activeDocId ? activeDocId : null,
        limit: 8,
      })
      setRagAnswer(answer)
    } catch (err) {
      setRagError(err instanceof Error ? err.message : "Hybrid RAG query failed")
    } finally {
      setRagLoading(false)
    }
  }

  const refreshAffectedDocs = async (docIds: string[]) => {
    await refreshWorkspace()
    const uniqueIds = new Set(docIds)
    if (activeDocId) uniqueIds.add(activeDocId)
    await Promise.all(
      [...uniqueIds].map((id) => loadDocBundle(id, { force: true }).catch(() => null)),
    )
  }

  const executeAgent = async (
    promptText: string,
    actionHint: AgentActionHint = "auto",
    confirmed = false,
  ) => {
    const trimmed = promptText.trim()
    if (!trimmed) return
    setAgentLoading(true)
    setAgentError(null)
    setLastAgentPrompt(trimmed)
    setPendingRequest({ prompt: trimmed, actionHint })
    try {
      const result = await aiRpc.runAgentAction({
        workspaceId: activeWorkspaceId,
        docId: activeDocId ?? null,
        prompt: trimmed,
        actionHint,
        confirmed,
      })
      setAgentResult(result)
      setUndoneInteractionId(null)
      if (result.status === "executed") {
        setPendingRequest(null)
        await refreshAffectedDocs(result.undoDocIds)
      }
    } catch (err) {
      setAgentError(err instanceof Error ? err.message : "Agent action failed")
    } finally {
      setAgentLoading(false)
    }
  }

  const handleUndoBatch = async () => {
    if (!agentResult || agentResult.undoDocIds.length === 0 || undoBusy) return
    setUndoBusy(true)
    try {
      const uniqueIds = [...new Set(agentResult.undoDocIds)]
      let undoneCount = 0
      for (const docId of uniqueIds) {
        const res = await rpcExpect(
          { op: "undo", params: { workspaceId: activeWorkspaceId, docId } },
          "undoRedo",
        )
        if (res.value.applied) undoneCount += 1
      }
      await refreshAffectedDocs(uniqueIds)
      setUndoneInteractionId(agentResult.interactionId)
      toast.success(
        undoneCount > 0
          ? `Reverted AI batch on ${undoneCount} document${undoneCount === 1 ? "" : "s"}`
          : "No further undo steps for this AI batch",
      )
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to undo AI batch")
    } finally {
      setUndoBusy(false)
    }
  }

  const isUndone =
    agentResult !== null && undoneInteractionId === agentResult.interactionId

  return (
    <aside
      data-testid="ai-copilot-drawer"
      aria-label="Looseleaf Copilot"
      className="flex h-full w-96 shrink-0 flex-col border-l-2 border-line bg-slip text-foreground shadow-slip max-md:fixed max-md:inset-y-0 max-md:right-0 max-md:z-50 max-md:w-[92vw] max-md:max-w-sm"
    >
      {/* Header with cobalt draft-ink provenance */}
      <div className="flex flex-col border-b border-line-soft bg-paper-shade/55 px-3 pt-2.5 pb-2">
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2">
            <span className="flex size-7 shrink-0 items-center justify-center rounded border border-ink-you/60 bg-sticky-blue/75 text-ink-you">
              <Icon name="sparkles" size={15} />
            </span>
            <div className="min-w-0">
              <div className="truncate font-script text-xl leading-none font-bold text-ink">
                Looseleaf Copilot
              </div>
              <div className="mt-0.5 flex items-center gap-1 font-type text-[10px] text-ink-you">
                <Icon name="pencil" size={10} />
                <span>Cobalt Draft Ink · 100% Local</span>
              </div>
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              onClick={() => openSettings("ai")}
              title="AI & MCP Settings"
              aria-label="Open AI and MCP settings"
              className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper hover:text-ink"
            >
              <Icon name="settings-2" size={14} />
            </button>
            <button
              type="button"
              onClick={() => setAiCopilotOpen(false)}
              title="Close Copilot (Ctrl/Cmd+J)"
              aria-label="Close Copilot"
              data-testid="ai-close-btn"
              className="flex size-7 items-center justify-center rounded text-ink-soft hover:bg-paper hover:text-ink"
            >
              <Icon name="x" size={15} />
            </button>
          </div>
        </div>

        {/* Active context badge */}
        <div className="mt-2 flex items-center gap-1.5 text-[11px] text-ink-muted">
          <Icon name={activeDocTitle ? "file-text" : "folder"} size={12} className="shrink-0 text-ink-you" />
          <span className="truncate font-hand">
            Context: <strong className="text-ink">{activeDocTitle || "All Workspace"}</strong>
          </span>
        </div>
      </div>

      {/* Tabs */}
      <Tabs
        value={tab}
        onValueChange={(v) => setTab(v as "ask" | "actions")}
        className="flex min-h-0 flex-1 flex-col"
      >
        <div className="border-b border-line-soft bg-paper/45 px-3 py-1.5">
          <TabsList className="grid w-full grid-cols-2">
            <TabsTrigger value="ask" data-testid="ai-tab-ask" className="gap-1.5 text-xs">
              <Icon name="search" size={13} />
              <span>Ask (RAG)</span>
            </TabsTrigger>
            <TabsTrigger value="actions" data-testid="ai-tab-actions" className="gap-1.5 text-xs">
              <Icon name="bot" size={13} />
              <span>Actions</span>
            </TabsTrigger>
          </TabsList>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto p-3">
          {/* ASK (GROUNDED HYBRID RAG) TAB */}
          <TabsContent value="ask" className="mt-0 flex flex-col gap-3">
            {/* Scope Toggle */}
            <div className="flex items-center justify-between gap-2">
              <span className="font-type text-[11px] uppercase tracking-wide text-ink-muted">
                Scope
              </span>
              <div className="inline-flex rounded border border-line-soft bg-paper p-0.5">
                <button
                  type="button"
                  disabled={!activeDocId}
                  onClick={() => setScope("doc")}
                  className={cn(
                    "rounded px-2 py-0.5 font-hand text-xs font-bold transition-colors disabled:opacity-40",
                    scope === "doc"
                      ? "bg-sticky-blue text-ink"
                      : "text-ink-muted hover:text-ink",
                  )}
                >
                  This Doc
                </button>
                <button
                  type="button"
                  onClick={() => setScope("all")}
                  className={cn(
                    "rounded px-2 py-0.5 font-hand text-xs font-bold transition-colors",
                    scope === "all"
                      ? "bg-sticky-blue text-ink"
                      : "text-ink-muted hover:text-ink",
                  )}
                >
                  All Workspace
                </button>
              </div>
            </div>

            {/* Query Composer */}
            <form
              onSubmit={(e) => {
                e.preventDefault()
                void runRag()
              }}
              className="flex flex-col gap-2"
            >
              <Textarea
                value={ragQuery}
                onChange={(e) => setRagQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault()
                    void runRag()
                  }
                }}
                placeholder="Ask anything grounded in your notes, boards & databases…"
                data-testid="ai-rag-input"
                rows={2}
                className="min-h-18 bg-paper text-sm text-ink-you"
              />
              <div className="flex items-center justify-between gap-2">
                <span className="font-type text-[10px] text-ink-muted">
                  FTS5 + 256-d INT8 Vector + Graph
                </span>
                <Button
                  type="submit"
                  size="xs"
                  disabled={ragLoading || !ragQuery.trim()}
                  data-testid="ai-rag-submit"
                >
                  {ragLoading ? (
                    <Icon name="loader-circle" size={13} className="animate-spin" />
                  ) : (
                    <Icon name="send" size={13} />
                  )}
                  <span>Ask Notes</span>
                </Button>
              </div>
            </form>

            {ragError && (
              <div className="flex items-start gap-2 rounded border border-destructive/60 bg-sticky-pink/40 p-2.5 text-xs text-ink">
                <Icon name="circle-alert" size={14} className="mt-0.5 shrink-0 text-destructive" />
                <span>{ragError}</span>
              </div>
            )}

            {ragAnswer ? (
              <Paper
                stock="slip"
                tilt={false}
                className="flex flex-col gap-2.5 border border-ink-you/45 border-l-4 border-l-ink-you p-3"
                data-testid="ai-rag-answer"
              >
                {/* Answer provenance bar */}
                <div className="flex flex-wrap items-center justify-between gap-1.5 border-b border-dashed border-line-soft pb-1.5">
                  <div className="flex items-center gap-1.5">
                    <Badge
                      variant={ragAnswer.grounded ? "default" : "outline"}
                      size="sm"
                      className="gap-1 text-[11px]"
                    >
                      <Icon
                        name={ragAnswer.grounded ? "circle-check" : "info"}
                        size={11}
                      />
                      <span>{ragAnswer.grounded ? "Grounded" : "Low Context"}</span>
                    </Badge>
                    <span className="font-type text-[10px] text-ink-you">
                      {ragAnswer.providerUsed}
                    </span>
                  </div>
                  <span className="font-mono text-[10px] text-ink-muted">
                    {ragAnswer.latencyMs}ms
                  </span>
                </div>

                {/* Answer body with inline clickable citations */}
                <GroundedAnswerMarkdown
                  markdown={ragAnswer.answerMarkdown}
                  citations={ragAnswer.citations}
                  onOpenCitation={handleOpenCitation}
                />

                {/* Cited Notes Chips (unique testId per citation index) */}
                {ragAnswer.citations.length > 0 && (
                  <div className="flex flex-col gap-1.5 border-t border-line-soft pt-2">
                    <div className="font-type text-[10px] uppercase tracking-wide text-ink-muted">
                      Cited Notes ({ragAnswer.citations.length})
                    </div>
                    <div className="flex flex-col gap-1.5">
                      {ragAnswer.citations.map((citation) => (
                        <button
                          key={`${citation.docId}-${citation.index}`}
                          type="button"
                          data-testid={`ai-citation-${citation.index}`}
                          onClick={() => handleOpenCitation(citation)}
                          className="group flex flex-col gap-0.5 rounded border border-line-soft bg-paper/90 px-2 py-1.5 text-left transition-colors hover:border-ink-you hover:bg-sticky-blue/35"
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="flex min-w-0 items-center gap-1.5">
                              <span className="inline-flex shrink-0 items-center rounded border border-ink-you/60 bg-sticky-blue/70 px-1 font-mono text-[10px] font-bold text-ink-you">
                                [{citation.index}]
                              </span>
                              <span className="truncate font-hand text-xs font-bold text-ink">
                                {citation.docTitle}
                              </span>
                            </span>
                            <Icon
                              name="external-link"
                              size={11}
                              className="shrink-0 text-ink-muted group-hover:text-ink-you"
                            />
                          </div>
                          <p className="line-clamp-2 text-[11px] text-ink-soft">
                            {citation.snippet}
                          </p>
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {/* Collapsible Hybrid Retrieval Breakdown */}
                <div className="border-t border-line-soft pt-1.5">
                  <button
                    type="button"
                    data-testid="ai-hybrid-sources-toggle"
                    onClick={() => setShowHybridSources((v) => !v)}
                    className="flex w-full items-center justify-between rounded px-1 py-1 font-hand text-xs font-bold text-ink-soft hover:bg-paper-shade hover:text-ink"
                  >
                    <span className="flex items-center gap-1.5">
                      <Icon
                        name={showHybridSources ? "chevron-down" : "chevron-right"}
                        size={13}
                      />
                      <span>
                        Hybrid Sources (FTS5 + Vector + Graph) · {ragAnswer.retrievalHits.length}
                      </span>
                    </span>
                    <span className="font-mono text-[10px] text-ink-muted">
                      {ragAnswer.modelUsed}
                    </span>
                  </button>

                  {showHybridSources && (
                    <div className="mt-1.5 flex flex-col gap-1.5">
                      {ragAnswer.retrievalHits.length === 0 ? (
                        <p className="px-1 text-xs text-ink-muted">
                          No retrieval hits matched this query.
                        </p>
                      ) : (
                        ragAnswer.retrievalHits.map((hit) => (
                          <HybridHitRow
                            key={hit.chunkId}
                            hit={hit}
                            onOpenDoc={(docId) => openDoc(docId, { openIn: "peek" })}
                          />
                        ))
                      )}
                    </div>
                  )}
                </div>

                <AiFeedbackBar
                  workspaceId={activeWorkspaceId}
                  interactionId={ragAnswer.interactionId}
                  prompt={lastRagPrompt}
                  outputSummary={ragAnswer.answerMarkdown}
                />
              </Paper>
            ) : (
              <StickyNote color="blue" tilt={false} className="min-h-0 w-full p-3 text-sm">
                <StickyNoteContent className="flex flex-col gap-1.5 font-hand text-xs leading-relaxed text-ink">
                  <div className="flex items-center gap-1.5 font-script text-lg font-bold text-ink-you">
                    <Icon name="sparkles" size={14} />
                    <span>Citation-Grounded Local RAG</span>
                  </div>
                  <p>
                    Every answer blends SQLite FTS5, local 256-d INT8 vector similarity, and
                    backlink graph boost — with clickable citations that peek the exact note.
                  </p>
                </StickyNoteContent>
                <StickyNoteFooter className="flex flex-wrap gap-1 pt-2">
                  {["Looseleaf", "Architecture", "SQLite"].map((sample) => (
                    <button
                      key={sample}
                      type="button"
                      onClick={() => {
                        setRagQuery(sample)
                        void runRag(sample)
                      }}
                      className="rounded border border-ink-you/45 bg-paper/85 px-2 py-0.5 font-hand text-[11px] font-bold text-ink-you hover:bg-paper"
                    >
                      Ask &ldquo;{sample}&rdquo;
                    </button>
                  ))}
                </StickyNoteFooter>
              </StickyNote>
            )}
          </TabsContent>

          {/* ACTIONS (UNDOABLE AGENT) TAB */}
          <TabsContent value="actions" className="mt-0 flex flex-col gap-3">
            {/* Natural-language composer */}
            <form
              onSubmit={(e) => {
                e.preventDefault()
                void executeAgent(agentPrompt, "auto", false)
              }}
              className="flex flex-col gap-2"
            >
              <Textarea
                value={agentPrompt}
                onChange={(e) => setAgentPrompt(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault()
                    void executeAgent(agentPrompt, "auto", false)
                  }
                }}
                placeholder="Describe an action (e.g., turn outline into mindmap, auto-tag notes, create a collection)…"
                data-testid="ai-agent-input"
                rows={2}
                className="min-h-18 bg-paper text-sm text-ink-you"
              />
              <div className="flex items-center justify-between gap-2">
                <span className="font-type text-[10px] text-ink-muted">
                  All edits are undoable local batches
                </span>
                <Button
                  type="submit"
                  size="xs"
                  disabled={agentLoading || !agentPrompt.trim()}
                  data-testid="ai-agent-submit"
                >
                  {agentLoading ? (
                    <Icon name="loader-circle" size={13} className="animate-spin" />
                  ) : (
                    <Icon name="sparkles" size={13} />
                  )}
                  <span>Run Action</span>
                </Button>
              </div>
            </form>

            {/* 1-Click Quick Action Chips */}
            <div className="flex flex-col gap-1.5">
              <div className="font-type text-[10px] uppercase tracking-wide text-ink-muted">
                Quick Actions
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                {QUICK_ACTIONS.map((action) => {
                  const disabled = agentLoading || (Boolean(action.requiresDoc) && !activeDocId)
                  return (
                    <button
                      key={action.hint}
                      type="button"
                      disabled={disabled}
                      data-testid={`ai-quick-${action.hint}`}
                      onClick={() => {
                        setAgentPrompt(action.prompt)
                        void executeAgent(action.prompt, action.hint, false)
                      }}
                      className="flex items-center gap-1.5 rounded border border-line-soft bg-paper px-2 py-1.5 text-left font-hand text-xs font-bold text-ink transition-colors hover:border-ink-you hover:bg-sticky-blue/40 disabled:cursor-not-allowed disabled:opacity-45"
                    >
                      <Icon name={action.icon} size={13} className="shrink-0 text-ink-you" />
                      <span className="min-w-0 truncate">{action.label}</span>
                    </button>
                  )
                })}
              </div>
            </div>

            {agentError && (
              <div className="flex items-start gap-2 rounded border border-destructive/60 bg-sticky-pink/40 p-2.5 text-xs text-ink">
                <Icon name="circle-alert" size={14} className="mt-0.5 shrink-0 text-destructive" />
                <span>{agentError}</span>
              </div>
            )}

            {/* Stamp Confirmation Dialog */}
            {agentResult?.status === "needsConfirmation" && (
              <Paper
                stock="card"
                tilt={false}
                data-testid="ai-confirm-dialog"
                className="flex flex-col gap-2.5 border-2 border-dashed border-destructive/75 bg-sticky-orange/25 p-3"
              >
                <div className="flex items-start gap-2">
                  <Icon
                    name="shield-alert"
                    size={18}
                    className="mt-0.5 shrink-0 text-destructive"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="font-script text-lg leading-tight font-bold text-destructive">
                      Confirmation Required
                    </div>
                    <p className="mt-0.5 font-hand text-xs text-ink">
                      {agentResult.confirmationReason || agentResult.summary}
                    </p>
                  </div>
                </div>

                {agentResult.plannedActions.length > 0 && (
                  <ul className="flex flex-col gap-1 rounded border border-line-soft bg-paper/80 px-2.5 py-2 font-mono text-[11px] text-ink-soft">
                    {agentResult.plannedActions.map((step, i) => (
                      <li key={i} className="flex items-start gap-1.5">
                        <span className="text-marker">•</span>
                        <span>{step}</span>
                      </li>
                    ))}
                  </ul>
                )}

                <div className="flex items-center justify-end gap-2">
                  <Button
                    size="xs"
                    variant="outline"
                    data-testid="ai-confirm-cancel"
                    onClick={() => {
                      setAgentResult(null)
                      setPendingRequest(null)
                    }}
                  >
                    Cancel
                  </Button>
                  <Button
                    size="xs"
                    variant="destructive"
                    disabled={agentLoading}
                    data-testid="ai-confirm-btn"
                    onClick={() => {
                      const req = pendingRequest ?? {
                        prompt: lastAgentPrompt,
                        actionHint: "auto" as AgentActionHint,
                      }
                      void executeAgent(req.prompt, req.actionHint, true)
                    }}
                  >
                    <Icon name="check" size={13} />
                    <span>Confirm Action</span>
                  </Button>
                </div>
              </Paper>
            )}

            {/* Execution Receipt Card */}
            {agentResult?.status === "executed" && (
              <Paper
                stock="receipt"
                tilt={false}
                data-testid="ai-receipt-card"
                className="flex flex-col gap-2.5 border border-line p-3"
              >
                <div className="flex items-start justify-between gap-2 border-b border-dashed border-line pb-2">
                  <div>
                    <div className="flex items-center gap-1.5">
                      <Icon name="receipt" size={14} className="text-ink-you" />
                      <span className="font-type text-xs font-bold uppercase tracking-wider text-ink">
                        AI Execution Receipt
                      </span>
                    </div>
                    <div className="mt-0.5 font-mono text-[10px] text-ink-muted">
                      {agentResult.providerUsed} · {agentResult.latencyMs}ms
                    </div>
                  </div>
                  <Badge variant="outline" size="sm" className="shrink-0 font-mono text-[11px]">
                    +{agentResult.changes.length} items
                  </Badge>
                </div>

                <p className="font-hand text-sm leading-snug text-ink">{agentResult.summary}</p>

                {agentResult.changes.length > 0 && (
                  <div className="flex flex-col gap-1 border-t border-dashed border-line-soft pt-2">
                    {agentResult.changes.map((change, idx) => (
                      <div
                        key={`${change.targetId}-${idx}`}
                        className="flex items-start justify-between gap-2 rounded bg-paper/75 px-2 py-1 text-xs"
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5">
                            <span className="rounded bg-sticky-blue/70 px-1 font-mono text-[10px] text-ink-you">
                              {change.kind}
                            </span>
                            {change.docId ? (
                              <button
                                type="button"
                                onClick={() => openDoc(change.docId!, { openIn: "peek" })}
                                className="truncate font-hand font-bold text-link hover:underline"
                              >
                                {change.label}
                              </button>
                            ) : (
                              <span className="truncate font-hand font-bold text-ink">
                                {change.label}
                              </span>
                            )}
                          </div>
                          {change.detail && (
                            <div className="mt-0.5 text-[11px] text-ink-soft">{change.detail}</div>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}

                {agentResult.verificationWarnings.length > 0 && (
                  <div className="flex flex-col gap-1.5 border-t border-dashed border-line-soft pt-2">
                    <div className="font-type text-[10px] uppercase tracking-wide text-marker">
                      Verification Notes ({agentResult.verificationWarnings.length})
                    </div>
                    {agentResult.verificationWarnings.map((w) => (
                      <WarningMarker key={w.id} warning={w} />
                    ))}
                  </div>
                )}

                {/* 1-Click Undo AI Batch */}
                {agentResult.undoDocIds.length > 0 && (
                  <Button
                    size="xs"
                    variant="outline"
                    disabled={undoBusy || isUndone}
                    data-testid="ai-undo-btn"
                    onClick={() => void handleUndoBatch()}
                    className="w-full justify-center border-ink-you/60 text-ink-you hover:bg-sticky-blue/50"
                  >
                    {undoBusy ? (
                      <Icon name="loader-circle" size={13} className="animate-spin" />
                    ) : (
                      <Icon name={isUndone ? "check" : "undo-2"} size={13} />
                    )}
                    <span>{isUndone ? "Batch Undone" : "Undo AI Batch"}</span>
                  </Button>
                )}

                {/* Follow-Up Chips */}
                {agentResult.followUpChips.length > 0 && (
                  <div className="flex flex-wrap gap-1.5 border-t border-dashed border-line-soft pt-2">
                    {agentResult.followUpChips.map((chip) => (
                      <button
                        key={`${chip.actionHint}-${chip.label}`}
                        type="button"
                        disabled={agentLoading}
                        onClick={() => {
                          setAgentPrompt(chip.prompt)
                          void executeAgent(chip.prompt, chip.actionHint, false)
                        }}
                        className="rounded-full border border-ink-you/45 bg-paper px-2.5 py-0.5 font-hand text-[11px] font-bold text-ink-you hover:bg-sticky-blue/45 disabled:opacity-45"
                      >
                        {chip.label}
                      </button>
                    ))}
                  </div>
                )}

                <AiFeedbackBar
                  workspaceId={activeWorkspaceId}
                  interactionId={agentResult.interactionId}
                  prompt={lastAgentPrompt}
                  outputSummary={agentResult.summary}
                />
              </Paper>
            )}
          </TabsContent>
        </div>
      </Tabs>
    </aside>
  )
}
