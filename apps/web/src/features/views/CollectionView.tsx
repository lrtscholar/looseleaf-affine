import * as React from "react"
import { toast } from "sonner"

import { rpcExpect } from "@/api/client"
import type {
  Collection,
  CollectionRule,
  EvaluatedCollection,
  FilterMethod,
  FilterValue,
  RuleField,
  SortDirection,
} from "@/api/types"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Input } from "@/components/ui/input"
import { Paper } from "@/components/ui/paper"
import { cn } from "@/lib/utils"
import { DocIcon, formatRelativeDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

const DATE_PRESET_METHODS: ReadonlyArray<{ value: FilterMethod; label: string; needsValue: "none" | "date" | "range" }> = [
  { value: "last3Days", label: "Last 3 days", needsValue: "none" },
  { value: "last7Days", label: "Last 7 days", needsValue: "none" },
  { value: "last15Days", label: "Last 15 days", needsValue: "none" },
  { value: "last30Days", label: "Last 30 days", needsValue: "none" },
  { value: "thisWeek", label: "This week", needsValue: "none" },
  { value: "thisMonth", label: "This month", needsValue: "none" },
  { value: "thisQuarter", label: "This quarter", needsValue: "none" },
  { value: "thisYear", label: "This year", needsValue: "none" },
  { value: "after", label: "After date", needsValue: "date" },
  { value: "before", label: "Before date", needsValue: "date" },
  { value: "between", label: "Between dates", needsValue: "range" },
  { value: "isEmpty", label: "Is empty", needsValue: "none" },
  { value: "isNotEmpty", label: "Is not empty", needsValue: "none" },
]

const TEXT_METHODS: ReadonlyArray<{ value: FilterMethod; label: string }> = [
  { value: "contains", label: "Contains" },
  { value: "notContains", label: "Does not contain" },
  { value: "startsWith", label: "Starts with" },
  { value: "endsWith", label: "Ends with" },
  { value: "is", label: "Is" },
  { value: "isNot", label: "Is not" },
  { value: "isEmpty", label: "Is empty" },
  { value: "isNotEmpty", label: "Is not empty" },
]

const TAG_METHODS: ReadonlyArray<{ value: FilterMethod; label: string }> = [
  { value: "includeAnyOf", label: "Includes any of" },
  { value: "includeAll", label: "Includes all of" },
  { value: "notIncludeAnyOf", label: "Does not include any" },
  { value: "notIncludeAll", label: "Does not include all" },
  { value: "isEmpty", label: "Is empty" },
  { value: "isNotEmpty", label: "Is not empty" },
]

const BOOL_METHODS: ReadonlyArray<{ value: FilterMethod; label: string }> = [
  { value: "is", label: "Is" },
  { value: "isNot", label: "Is not" },
]

const NUM_METHODS: ReadonlyArray<{ value: FilterMethod; label: string }> = [
  { value: "eq", label: "=" },
  { value: "neq", label: "≠" },
  { value: "gt", label: ">" },
  { value: "gte", label: "≥" },
  { value: "lt", label: "<" },
  { value: "lte", label: "≤" },
  { value: "isEmpty", label: "Is empty" },
  { value: "isNotEmpty", label: "Is not empty" },
]

function encodeFieldKey(field: RuleField): string {
  return field.kind === "customProperty" ? `custom:${field.propertyId}` : field.kind
}

function decodeFieldKey(key: string): RuleField {
  if (key.startsWith("custom:")) {
    return { kind: "customProperty", propertyId: key.slice(7) }
  }
  return { kind: key as Exclude<RuleField["kind"], "customProperty"> }
}

function methodNoValue(method: FilterMethod): boolean {
  return (
    method === "isEmpty" ||
    method === "isNotEmpty" ||
    method === "last3Days" ||
    method === "last7Days" ||
    method === "last15Days" ||
    method === "last30Days" ||
    method === "thisWeek" ||
    method === "thisMonth" ||
    method === "thisQuarter" ||
    method === "thisYear"
  )
}

export function CollectionView({ collectionId }: { collectionId: string }): React.JSX.Element {
  const {
    activeWorkspaceId,
    activeWorkspace,
    collections,
    docs,
    tags,
    folders,
    upsertCollection,
    deleteCollection,
    openDoc,
    openView,
    toggleFavorite,
    favorites,
  } = useWorkspace()

  const collection = collections.find((c) => c.id === collectionId) ?? null
  const [evaluated, setEvaluated] = React.useState<EvaluatedCollection | null>(null)
  const [loading, setLoading] = React.useState(false)
  const [editingName, setEditingName] = React.useState(false)
  const [nameDraft, setNameDraft] = React.useState(collection?.name ?? "")
  const [showRuleBuilder, setShowRuleBuilder] = React.useState(true)
  const [addDocId, setAddDocId] = React.useState("")

  const customProps = activeWorkspace?.customProperties ?? []

  React.useEffect(() => {
    setNameDraft(collection?.name ?? "")
  }, [collection?.name])

  const evaluate = React.useCallback(async () => {
    if (!activeWorkspaceId || !collectionId) return
    setLoading(true)
    try {
      const res = await rpcExpect(
        { op: "evaluateCollection", params: { workspaceId: activeWorkspaceId, collectionId } },
        "evaluatedCollection",
      )
      setEvaluated(res.value)
    } catch {
      setEvaluated(null)
    } finally {
      setLoading(false)
    }
  }, [activeWorkspaceId, collectionId])

  React.useEffect(() => {
    void evaluate()
  }, [evaluate, collection, docs])

  if (!collection) {
    return (
      <div className="mx-auto max-w-4xl p-6">
        <Paper stock="paper" tilt={false} className="flex flex-col items-center gap-3 p-10 text-center">
          <Icon name="sparkles" size={28} className="text-ink-muted" />
          <p className="font-hand text-lg font-bold">Collection not found</p>
          <Button size="sm" onClick={() => openView({ kind: "all-docs" })}>
            Back to All Docs
          </Button>
        </Paper>
      </div>
    )
  }

  const isPinned = favorites.some(
    (f) => f.target.kind === "collection" && f.target.collectionId === collection.id,
  )

  const saveCollection = async (next: Collection) => {
    const saved = await upsertCollection(next)
    if (saved) await evaluate()
  }

  const addRule = async () => {
    const newRule: CollectionRule = {
      field: { kind: "primaryMode" },
      method: "is",
      value: { type: "string", value: "page" },
    }
    await saveCollection({ ...collection, rules: [...collection.rules, newRule] })
  }

  const updateRule = async (idx: number, nextRule: CollectionRule) => {
    const nextRules = collection.rules.slice()
    nextRules[idx] = nextRule
    await saveCollection({ ...collection, rules: nextRules })
  }

  const removeRule = async (idx: number) => {
    await saveCollection({
      ...collection,
      rules: collection.rules.filter((_, i) => i !== idx),
    })
  }

  const addManualDoc = async () => {
    if (!addDocId) return
    if (collection.allowList.includes(addDocId)) {
      toast.info("Document is already pinned in this collection")
      return
    }
    await saveCollection({
      ...collection,
      allowList: [...collection.allowList, addDocId],
    })
    setAddDocId("")
    toast.success("Added document to collection")
  }

  const removeManualDoc = async (docId: string) => {
    await saveCollection({
      ...collection,
      allowList: collection.allowList.filter((id) => id !== docId),
    })
  }

  const getFieldCategory = (field: RuleField): "text" | "tags" | "mode" | "date" | "bool" | "folder" | "number" => {
    switch (field.kind) {
      case "title":
        return "text"
      case "tags":
        return "tags"
      case "primaryMode":
        return "mode"
      case "createdAt":
      case "updatedAt":
      case "journalDate":
        return "date"
      case "favorite":
      case "isJournal":
      case "hasBacklinks":
        return "bool"
      case "folderId":
        return "folder"
      case "customProperty": {
        const def = customProps.find((p) => p.id === field.propertyId)
        if (def?.propertyType === "number") return "number"
        if (def?.propertyType === "checkbox") return "bool"
        if (def?.propertyType === "date") return "date"
        if (def?.propertyType === "tags") return "tags"
        return "text"
      }
    }
  }

  const defaultRuleForField = (field: RuleField): CollectionRule => {
    const cat = getFieldCategory(field)
    switch (cat) {
      case "date":
        return { field, method: "last7Days", value: null }
      case "tags":
        return { field, method: "includeAnyOf", value: { type: "strings", value: tags[0] ? [tags[0].name] : [] } }
      case "mode":
        return { field, method: "is", value: { type: "string", value: "page" } }
      case "bool":
        return { field, method: "is", value: { type: "bool", value: true } }
      case "folder":
        return { field, method: "is", value: { type: "string", value: folders[0]?.id ?? "" } }
      case "number":
        return { field, method: "gte", value: { type: "number", value: 0 } }
      default:
        return { field, method: "contains", value: { type: "string", value: "" } }
    }
  }

  const selectableDocs = docs.filter((d) => !d.isTemplate && !collection.allowList.includes(d.id))

  return (
    <div className="mx-auto flex w-full max-w-5xl flex-col gap-4 p-4 sm:p-6" data-testid="view-collection">
      <Paper stock="paper" tilt={false} className="flex flex-col gap-4 p-5 sm:p-6">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <DocIcon icon={collection.icon} fallback="sparkles" size={24} className="text-ink-you" />
            {editingName ? (
              <div className="flex items-center gap-2">
                <Input
                  value={nameDraft}
                  onChange={(e) => setNameDraft(e.target.value)}
                  className="h-8 w-56"
                  autoFocus
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      setEditingName(false)
                      if (nameDraft.trim()) void saveCollection({ ...collection, name: nameDraft.trim() })
                    } else if (e.key === "Escape") {
                      setEditingName(false)
                      setNameDraft(collection.name)
                    }
                  }}
                />
                <Button
                  size="xs"
                  onClick={() => {
                    setEditingName(false)
                    if (nameDraft.trim()) void saveCollection({ ...collection, name: nameDraft.trim() })
                  }}
                >
                  Save
                </Button>
              </div>
            ) : (
              <div>
                <button
                  type="button"
                  onClick={() => setEditingName(true)}
                  className="font-script text-3xl leading-none font-bold text-ink hover:underline"
                  title="Click to rename collection"
                >
                  {collection.name}
                </button>
                <p className="text-xs text-ink-muted">
                  Smart Collection • {evaluated?.totalDocs ?? 0} matching documents
                </p>
              </div>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              size="xs"
              variant="outline"
              onClick={() => setShowRuleBuilder((v) => !v)}
              data-testid="btn-toggle-rule-builder"
            >
              <Icon name="list-filter" size={14} />
              <span>{showRuleBuilder ? "Hide Rules" : `Rules (${collection.rules.length})`}</span>
            </Button>
            <Button
              size="xs"
              variant="outline"
              onClick={() =>
                void toggleFavorite({ kind: "collection", collectionId: collection.id })
              }
            >
              <Icon name="star" size={14} className={isPinned ? "text-marker" : undefined} />
              <span>{isPinned ? "Pinned" : "Pin"}</span>
            </Button>
            <Button
              size="xs"
              variant="destructive"
              onClick={async () => {
                await deleteCollection(collection.id)
                openView({ kind: "all-docs" })
              }}
            >
              <Icon name="trash" size={14} />
              <span>Delete</span>
            </Button>
          </div>
        </div>

        {/* Smart Rule Builder */}
        {showRuleBuilder && (
          <div className="flex flex-col gap-3 rounded border border-line-soft bg-slip/85 p-3.5" data-testid="collection-rule-builder">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-sm">
                <span className="font-hand font-bold text-ink">Match</span>
                <button
                  type="button"
                  onClick={() => void saveCollection({ ...collection, matchAll: !collection.matchAll })}
                  className="rounded border border-ink bg-hi-select/50 px-2 py-0.5 font-hand text-xs font-bold text-ink"
                  data-testid="btn-collection-match-mode"
                >
                  {collection.matchAll ? "ALL rules (AND)" : "ANY rule (OR)"}
                </button>
              </div>

              <div className="flex flex-wrap items-center gap-2 text-xs">
                <label className="inline-flex items-center gap-1 font-hand">
                  <span className="text-ink-muted">Group by:</span>
                  <select
                    value={collection.groupBy ? encodeFieldKey(collection.groupBy.field) : "none"}
                    onChange={(e) => {
                      const val = e.target.value
                      void saveCollection({
                        ...collection,
                        groupBy:
                          val === "none" ? null : { field: decodeFieldKey(val), direction: "asc" },
                      })
                    }}
                    className="rounded border border-line bg-paper px-1.5 py-0.5 font-hand"
                  >
                    <option value="none">None</option>
                    <option value="primaryMode">Mode</option>
                    <option value="tags">Tags</option>
                    <option value="folderId">Folder</option>
                    <option value="favorite">Favorite</option>
                  </select>
                </label>

                <label className="inline-flex items-center gap-1 font-hand">
                  <span className="text-ink-muted">Sort:</span>
                  <select
                    value={collection.orderBy ? encodeFieldKey(collection.orderBy.field) : "updatedAt"}
                    onChange={(e) =>
                      void saveCollection({
                        ...collection,
                        orderBy: {
                          field: decodeFieldKey(e.target.value),
                          direction: collection.orderBy?.direction ?? "desc",
                        },
                      })
                    }
                    className="rounded border border-line bg-paper px-1.5 py-0.5 font-hand"
                  >
                    <option value="updatedAt">Updated</option>
                    <option value="createdAt">Created</option>
                    <option value="title">Title</option>
                  </select>
                  <button
                    type="button"
                    onClick={() =>
                      void saveCollection({
                        ...collection,
                        orderBy: {
                          field: collection.orderBy?.field ?? { kind: "updatedAt" },
                          direction:
                            (collection.orderBy?.direction ?? "desc") === "asc"
                              ? ("desc" as SortDirection)
                              : ("asc" as SortDirection),
                        },
                      })
                    }
                    className="rounded border border-line bg-paper px-1.5 py-0.5"
                  >
                    {(collection.orderBy?.direction ?? "desc") === "asc" ? "↑" : "↓"}
                  </button>
                </label>

                <Button size="xs" variant="outline" onClick={() => void addRule()} data-testid="btn-add-collection-rule">
                  <Icon name="plus" size={12} />
                  <span>Add Rule</span>
                </Button>
              </div>
            </div>

            {collection.rules.length === 0 ? (
              <p className="text-xs text-ink-muted">
                No automatic rules yet — add a smart rule above or manually pin documents below.
              </p>
            ) : (
              <div className="flex flex-col gap-2">
                {collection.rules.map((rule, idx) => {
                  const cat = getFieldCategory(rule.field)
                  const methods =
                    cat === "date"
                      ? DATE_PRESET_METHODS
                      : cat === "tags"
                        ? TAG_METHODS
                        : cat === "bool" || cat === "mode" || cat === "folder"
                          ? BOOL_METHODS
                          : cat === "number"
                            ? NUM_METHODS
                            : TEXT_METHODS
                  const hideValue = methodNoValue(rule.method)

                  return (
                    <div
                      key={idx}
                      className="flex flex-wrap items-center gap-2 rounded border border-line-soft bg-paper px-2.5 py-1.5 text-sm"
                    >
                      {/* Field Selector */}
                      <select
                        value={encodeFieldKey(rule.field)}
                        onChange={(e) => {
                          const nextField = decodeFieldKey(e.target.value)
                          void updateRule(idx, defaultRuleForField(nextField))
                        }}
                        className="h-7 rounded border border-line bg-slip px-2 font-hand text-xs font-bold"
                      >
                        <option value="title">Title</option>
                        <option value="tags">Tags</option>
                        <option value="primaryMode">Mode</option>
                        <option value="createdAt">Created Date</option>
                        <option value="updatedAt">Updated Date</option>
                        <option value="favorite">Favorite</option>
                        <option value="folderId">Folder</option>
                        <option value="isJournal">Is Journal</option>
                        <option value="journalDate">Journal Date</option>
                        <option value="hasBacklinks">Has Backlinks</option>
                        {customProps.map((p) => (
                          <option key={p.id} value={`custom:${p.id}`}>
                            Prop: {p.name}
                          </option>
                        ))}
                      </select>

                      {/* Method Selector */}
                      <select
                        value={rule.method}
                        onChange={(e) => {
                          const nextMethod = e.target.value as FilterMethod
                          let nextValue: FilterValue | null = rule.value
                          if (methodNoValue(nextMethod)) {
                            nextValue = null
                          } else if (nextMethod === "between") {
                            nextValue = {
                              type: "dateRange",
                              value: { start: new Date().toISOString().slice(0, 10), end: new Date().toISOString().slice(0, 10) },
                            }
                          } else if (cat === "date" && (!nextValue || nextValue.type !== "date")) {
                            nextValue = { type: "date", value: new Date().toISOString().slice(0, 10) }
                          }
                          void updateRule(idx, { ...rule, method: nextMethod, value: nextValue })
                        }}
                        className="h-7 rounded border border-line bg-slip px-2 font-hand text-xs"
                      >
                        {methods.map((m) => (
                          <option key={m.value} value={m.value}>
                            {m.label}
                          </option>
                        ))}
                      </select>

                      {/* Value Editor */}
                      {!hideValue && cat === "mode" && (
                        <select
                          value={rule.value?.type === "string" ? rule.value.value : "page"}
                          onChange={(e) =>
                            void updateRule(idx, {
                              ...rule,
                              value: { type: "string", value: e.target.value },
                            })
                          }
                          className="h-7 rounded border border-line bg-slip px-2 font-hand text-xs"
                        >
                          <option value="page">Page</option>
                          <option value="edgeless">Edgeless</option>
                        </select>
                      )}

                      {!hideValue && cat === "bool" && (
                        <select
                          value={rule.value?.type === "bool" && !rule.value.value ? "false" : "true"}
                          onChange={(e) =>
                            void updateRule(idx, {
                              ...rule,
                              value: { type: "bool", value: e.target.value === "true" },
                            })
                          }
                          className="h-7 rounded border border-line bg-slip px-2 font-hand text-xs"
                        >
                          <option value="true">True</option>
                          <option value="false">False</option>
                        </select>
                      )}

                      {!hideValue && cat === "folder" && (
                        <select
                          value={rule.value?.type === "string" ? rule.value.value : ""}
                          onChange={(e) =>
                            void updateRule(idx, {
                              ...rule,
                              value: { type: "string", value: e.target.value },
                            })
                          }
                          className="h-7 rounded border border-line bg-slip px-2 font-hand text-xs"
                        >
                          <option value="">Select folder…</option>
                          {folders.map((f) => (
                            <option key={f.id} value={f.id}>
                              {f.name}
                            </option>
                          ))}
                        </select>
                      )}

                      {!hideValue && cat === "tags" && (
                        <div className="flex flex-wrap items-center gap-1">
                          {tags.map((t) => {
                            const current =
                              rule.value?.type === "strings" ? rule.value.value : []
                            const active = current.includes(t.name)
                            return (
                              <button
                                key={t.id}
                                type="button"
                                onClick={() => {
                                  const next = active
                                    ? current.filter((x) => x !== t.name)
                                    : [...current, t.name]
                                  void updateRule(idx, {
                                    ...rule,
                                    value: { type: "strings", value: next },
                                  })
                                }}
                                className={cn(
                                  "rounded border px-1.5 py-0.5 text-xs",
                                  active
                                    ? "ll-swipe border-ink font-bold"
                                    : "border-line-soft text-ink-muted",
                                )}
                              >
                                #{t.name}
                              </button>
                            )
                          })}
                        </div>
                      )}

                      {!hideValue && cat === "date" && rule.method === "between" && (
                        <div className="flex items-center gap-1 text-xs">
                          <input
                            type="date"
                            value={rule.value?.type === "dateRange" ? rule.value.value.start : ""}
                            onChange={(e) =>
                              void updateRule(idx, {
                                ...rule,
                                value: {
                                  type: "dateRange",
                                  value: {
                                    start: e.target.value,
                                    end:
                                      rule.value?.type === "dateRange"
                                        ? rule.value.value.end
                                        : e.target.value,
                                  },
                                },
                              })
                            }
                            className="h-7 rounded border border-line bg-slip px-1.5"
                          />
                          <span>to</span>
                          <input
                            type="date"
                            value={rule.value?.type === "dateRange" ? rule.value.value.end : ""}
                            onChange={(e) =>
                              void updateRule(idx, {
                                ...rule,
                                value: {
                                  type: "dateRange",
                                  value: {
                                    start:
                                      rule.value?.type === "dateRange"
                                        ? rule.value.value.start
                                        : e.target.value,
                                    end: e.target.value,
                                  },
                                },
                              })
                            }
                            className="h-7 rounded border border-line bg-slip px-1.5"
                          />
                        </div>
                      )}

                      {!hideValue && cat === "date" && rule.method !== "between" && (
                        <input
                          type="date"
                          value={rule.value?.type === "date" ? rule.value.value : ""}
                          onChange={(e) =>
                            void updateRule(idx, {
                              ...rule,
                              value: { type: "date", value: e.target.value },
                            })
                          }
                          className="h-7 rounded border border-line bg-slip px-1.5 text-xs"
                        />
                      )}

                      {!hideValue && cat === "number" && (
                        <input
                          type="number"
                          value={rule.value?.type === "number" ? rule.value.value : 0}
                          onChange={(e) =>
                            void updateRule(idx, {
                              ...rule,
                              value: { type: "number", value: Number(e.target.value) || 0 },
                            })
                          }
                          className="h-7 w-24 rounded border border-line bg-slip px-2 text-xs"
                        />
                      )}

                      {!hideValue && cat === "text" && (
                        <input
                          type="text"
                          value={rule.value?.type === "string" ? rule.value.value : ""}
                          onChange={(e) =>
                            void updateRule(idx, {
                              ...rule,
                              value: { type: "string", value: e.target.value },
                            })
                          }
                          placeholder="value…"
                          className="h-7 min-w-[120px] rounded border border-line bg-slip px-2 font-hand text-xs"
                        />
                      )}

                      <button
                        type="button"
                        onClick={() => void removeRule(idx)}
                        className="ms-auto rounded p-1 text-ink-muted hover:text-destructive"
                        aria-label="Remove rule"
                      >
                        <Icon name="x" size={14} />
                      </button>
                    </div>
                  )
                })}
              </div>
            )}

            {/* Manual Allow-List Picker */}
            <div className="flex flex-wrap items-center gap-2 border-t border-line-soft pt-2.5 text-xs">
              <span className="font-hand font-bold text-ink-soft">Manual Allow-List:</span>
              <select
                value={addDocId}
                onChange={(e) => setAddDocId(e.target.value)}
                className="h-7 max-w-[220px] rounded border border-line bg-paper px-2 font-hand text-xs"
                data-testid="collection-allowlist-select"
              >
                <option value="">Add doc to collection…</option>
                {selectableDocs.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.title || "Untitled"}
                  </option>
                ))}
              </select>
              <Button
                size="xs"
                variant="outline"
                disabled={!addDocId}
                onClick={() => void addManualDoc()}
                data-testid="btn-add-doc-to-collection"
              >
                <Icon name="plus" size={12} />
                <span>Add Doc</span>
              </Button>

              {collection.allowList.length > 0 && (
                <div className="flex flex-wrap gap-1">
                  {collection.allowList.map((id) => {
                    const doc = docs.find((d) => d.id === id)
                    return (
                      <Badge key={id} variant="secondary" size="sm">
                        <span>{doc?.title ?? id.slice(0, 6)}</span>
                        <button
                          type="button"
                          onClick={() => void removeManualDoc(id)}
                          className="ml-0.5 hover:text-destructive"
                          aria-label="Remove from allow-list"
                        >
                          <Icon name="x" size={11} />
                        </button>
                      </Badge>
                    )
                  })}
                </div>
              )}
            </div>
          </div>
        )}

        {/* Evaluated Results */}
        {loading ? (
          <div className="flex items-center gap-2 py-8 text-sm text-ink-muted">
            <Icon name="loader-circle" size={16} className="animate-spin" />
            <span>Evaluating rules in Rust query engine…</span>
          </div>
        ) : !evaluated || evaluated.totalDocs === 0 ? (
          <div className="flex flex-col items-center gap-2 py-10 text-center text-ink-muted">
            <Icon name="list-filter" size={28} className="opacity-60" />
            <p className="font-hand text-base font-bold text-ink">No documents match these collection rules yet.</p>
          </div>
        ) : (
          <div className="flex flex-col gap-4">
            {evaluated.groups.map((grp) => (
              <div key={grp.key} className="flex flex-col gap-1.5">
                {evaluated.groups.length > 1 && (
                  <div className="flex items-center gap-2 border-b border-line-soft pb-1">
                    <h3 className="font-script text-xl font-bold text-ink">{grp.label}</h3>
                    <Badge variant="outline" size="sm">
                      {grp.docs.length}
                    </Badge>
                  </div>
                )}
                {grp.docs.map((doc) => (
                  <div
                    key={doc.id}
                    onClick={() => openDoc(doc.id)}
                    className="flex cursor-pointer items-center justify-between gap-3 rounded border border-line-soft/70 bg-slip/60 px-3 py-2.5 transition-colors hover:ll-swipe"
                  >
                    <div className="flex min-w-0 items-center gap-2.5">
                      <DocIcon
                        icon={doc.icon}
                        fallback={doc.primaryMode === "edgeless" ? "frame" : "file-text"}
                        size={16}
                        className="shrink-0 text-ink-soft"
                      />
                      <div className="min-w-0">
                        <div className="truncate font-hand text-base font-bold text-ink">
                          {doc.title || "Untitled"}
                        </div>
                        {doc.excerpt && (
                          <div className="truncate text-xs text-ink-muted">{doc.excerpt}</div>
                        )}
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      <Badge variant="outline" size="sm">
                        {doc.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                      </Badge>
                      <span className="text-xs text-ink-muted">{formatRelativeDate(doc.updatedAt)}</span>
                    </div>
                  </div>
                ))}
              </div>
            ))}
          </div>
        )}
      </Paper>
    </div>
  )
}
