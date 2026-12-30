import * as React from "react"
import type {
  Block,
  BlockId,
  BlockKind,
  DatabaseModel,
  Doc,
  DocMode,
  DocSummary,
  LocalComment,
  PaperStock,
  RichTextSpan,
} from "@/api/types"
import { DatabaseBlock, type DatabaseBlockProps } from "@/features/database"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover"
import { Quote } from "@/components/ui/quote"
import { Separator } from "@/components/ui/separator"
import type { IconName } from "@/lib/ink/art/icons"
import { cn } from "@/lib/utils"
import {
  AttachmentBlockView,
  BookmarkBlockView,
  CodeBlockView,
  EmbedDocBlockView,
  EmbedWebBlockView,
  ImageBlockView,
  LatexBlockView,
  NoteContainerBlockView,
  SimpleTableBlockView,
  SurfaceRefBlockView,
} from "./blocks/SpecialBlocks"
import { CALLOUT_ICON_OPTIONS, DocIconView } from "./icon-utils"
import { formatListNumber } from "./rich-text"
import { RichTextInput, type RichTextInputHandle } from "./RichTextInput"
import type { MentionTriggerState, SlashTriggerState, TextSelectionState } from "./types"

const CALLOUT_TONES: readonly {
  id: string
  label: string
  stock: PaperStock
  border: string
  swatch: string
}[] = [
  { id: "yellow", label: "Yellow", stock: "sticky-yellow", border: "border-hi-deep/50", swatch: "bg-sticky-yellow" },
  { id: "blue", label: "Blue", stock: "sticky-blue", border: "border-ink-you/40", swatch: "bg-sticky-blue" },
  { id: "green", label: "Green", stock: "sticky-green", border: "border-green/45", swatch: "bg-sticky-green" },
  { id: "red", label: "Red", stock: "sticky-pink", border: "border-red/45", swatch: "bg-sticky-pink" },
  { id: "kraft", label: "Kraft", stock: "kraft", border: "border-pencil-mark/70", swatch: "bg-kraft" },
]

function resolveCalloutTone(tone: string) {
  const lower = tone.toLowerCase()
  if (lower === "info" || lower === "blue") return CALLOUT_TONES[1]
  if (lower === "success" || lower === "green") return CALLOUT_TONES[2]
  if (lower === "danger" || lower === "error" || lower === "red") return CALLOUT_TONES[3]
  if (lower === "kraft" || lower === "neutral") return CALLOUT_TONES[4]
  return CALLOUT_TONES[0]
}

const HEADING_CLASSES: Record<number, string> = {
  1: "font-script text-[1.95em] leading-[1.18] font-bold mt-4 mb-1 text-ink",
  2: "font-script text-[1.58em] leading-[1.22] font-bold mt-3.5 mb-1 text-ink",
  3: "font-hand text-[1.3em] leading-[1.28] font-bold mt-3 mb-0.5 text-ink",
  4: "font-hand text-[1.15em] leading-[1.32] font-bold mt-2.5 text-ink",
  5: "font-hand text-[1.05em] leading-[1.35] font-bold mt-2 text-ink-soft",
  6: "font-type text-[0.95em] leading-[1.35] font-bold uppercase tracking-wide mt-2 text-ink-muted",
}

const TURN_INTO_LIST: readonly { label: string; icon: IconName; kind: BlockKind }[] = [
  { label: "Paragraph", icon: "file-text", kind: { type: "paragraph" } },
  { label: "Heading 1", icon: "pencil", kind: { type: "heading", level: 1, collapsed: false } },
  { label: "Heading 2", icon: "pencil", kind: { type: "heading", level: 2, collapsed: false } },
  { label: "Heading 3", icon: "pencil", kind: { type: "heading", level: 3, collapsed: false } },
  { label: "Bulleted List", icon: "list", kind: { type: "bulletedList", collapsed: false } },
  { label: "Numbered List", icon: "list-filter", kind: { type: "numberedList", collapsed: false } },
  { label: "To-do List", icon: "square-check", kind: { type: "todoList", checked: false, collapsed: false } },
  { label: "Quote", icon: "message-square", kind: { type: "quote" } },
  { label: "Callout", icon: "lightbulb", kind: { type: "callout", icon: "lightbulb", tone: "yellow" } },
  {
    label: "Code Block",
    icon: "code",
    kind: {
      type: "code",
      language: "typescript",
      caption: "",
      lineNumbers: true,
      wrap: false,
      previewMode: "code",
    },
  },
]

export interface BlockItemProps {
  workspaceId: string
  doc: Doc
  block: Block
  depth: number
  numberedIndex: number
  databases: Record<string, DatabaseModel>
  allDocs: DocSummary[]
  codeLineNumbers: boolean
  isSelected: boolean
  isHighlightedFlash: boolean
  dragOverPosition: "before" | "after" | null
  slashOpen: boolean
  mentionOpen: boolean
  findRanges: { start: number; end: number; isActive: boolean }[]
  blockComments: LocalComment[]
  renderDatabase?: (props: DatabaseBlockProps) => React.ReactNode
  renderChildren: (parent: Block, depth: number) => React.ReactNode
  onUpdateBlock: (
    blockId: BlockId,
    patch: { kind?: BlockKind; content?: RichTextSpan[] },
    immediate?: boolean,
  ) => void
  onTransformBlock?: (blockId: BlockId, kind: BlockKind, content: RichTextSpan[]) => void
  onSplitBlock: (blockId: BlockId, before: RichTextSpan[], after: RichTextSpan[]) => void
  onBackspaceAtStart: (blockId: BlockId) => void
  onIndentBlock: (blockId: BlockId) => void
  onOutdentBlock: (blockId: BlockId) => void
  onDuplicateBlock: (blockId: BlockId) => void
  onDeleteBlock: (blockId: BlockId) => void
  onMoveBlockRelative: (blockId: BlockId, direction: "up" | "down") => void
  onConvertToDatabase: (blockIds: BlockId[]) => Promise<void>
  onConvertDatabaseToBlocks: (databaseId: string) => Promise<void>
  onSplitNoteHere: (blockId: BlockId) => void
  onInsertBlockInsideContainer: (containerId: BlockId) => void
  onToggleSelectBlock: (blockId: BlockId, shiftKey: boolean) => void
  onDragStartBlock: (blockId: BlockId) => void
  onDragOverBlock: (blockId: BlockId, pos: "before" | "after") => void
  onDropOnBlock: (targetBlockId: BlockId, pos: "before" | "after") => void
  onDragEndBlock: () => void
  onFocusPrevBlock: (blockId: BlockId) => void
  onFocusNextBlock: (blockId: BlockId) => void
  onSelectionChange: (sel: TextSelectionState | null) => void
  onTriggerSlash: (trigger: SlashTriggerState | null) => void
  onTriggerMention: (trigger: MentionTriggerState | null) => void
  onOpenLinkEditor: (sel: TextSelectionState) => void
  onFocusBlock: (blockId: BlockId) => void
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
  onDatabaseChange: (db: DatabaseModel) => void
  onReplyComment: (commentId: string, body: string) => Promise<void>
  onResolveComment: (commentId: string, resolved: boolean) => Promise<void>
  onDeleteComment: (commentId: string) => Promise<void>
  registerHandle: (blockId: BlockId, handle: RichTextInputHandle | null) => void
}

export const BlockItem = React.memo(function BlockItem({
  workspaceId,
  doc,
  block,
  depth,
  numberedIndex,
  databases,
  allDocs,
  codeLineNumbers,
  isSelected,
  isHighlightedFlash,
  dragOverPosition,
  slashOpen,
  mentionOpen,
  findRanges,
  blockComments,
  renderDatabase,
  renderChildren,
  onUpdateBlock,
  onTransformBlock,
  onSplitBlock,
  onBackspaceAtStart,
  onIndentBlock,
  onOutdentBlock,
  onDuplicateBlock,
  onDeleteBlock,
  onMoveBlockRelative,
  onConvertToDatabase,
  onConvertDatabaseToBlocks,
  onSplitNoteHere,
  onInsertBlockInsideContainer,
  onToggleSelectBlock,
  onDragStartBlock,
  onDragOverBlock,
  onDropOnBlock,
  onDragEndBlock,
  onFocusPrevBlock,
  onFocusNextBlock,
  onSelectionChange,
  onTriggerSlash,
  onTriggerMention,
  onOpenLinkEditor,
  onFocusBlock,
  onOpenDoc,
  onDatabaseChange,
  onReplyComment,
  onResolveComment,
  onDeleteComment,
  registerHandle,
}: BlockItemProps) {
  const [copiedLink, setCopiedLink] = React.useState(false)
  const [calloutPopoverOpen, setCalloutPopoverOpen] = React.useState(false)
  const [commentsOpen, setCommentsOpen] = React.useState(false)
  const [replyDrafts, setReplyDrafts] = React.useState<Record<string, string>>({})

  const kind = block.kind

  const isHeading = kind.type === "heading"
  const isCollapsibleList =
    (kind.type === "bulletedList" ||
      kind.type === "numberedList" ||
      kind.type === "todoList") &&
    block.children.length > 0
  const showCollapseBtn = isHeading || isCollapsibleList
  const isCollapsed =
    kind.type === "heading" ||
    kind.type === "bulletedList" ||
    kind.type === "numberedList" ||
    kind.type === "todoList"
      ? kind.collapsed
      : false

  const toggleCollapse = () => {
    if (
      kind.type === "heading" ||
      kind.type === "bulletedList" ||
      kind.type === "numberedList" ||
      kind.type === "todoList"
    ) {
      onUpdateBlock(block.id, { kind: { ...kind, collapsed: !kind.collapsed } }, true)
    }
  }

  const handleCopyBlockLink = async () => {
    const link = `${window.location.origin}${window.location.pathname}#block-${block.id}`
    try {
      await navigator.clipboard.writeText(link)
    } catch {
      // ignore clipboard errors in restricted environments
    }
    setCopiedLink(true)
    window.setTimeout(() => setCopiedLink(false), 1400)
  }

  const commonRichProps = {
    blockId: block.id,
    kind,
    spans: block.content,
    allDocs,
    findRanges,
    slashOpen,
    mentionOpen,
    onChangeSpans: (nextSpans: RichTextSpan[], immediate?: boolean) =>
      onUpdateBlock(block.id, { content: nextSpans }, immediate),
    onTransformKind: (nextKind: BlockKind, nextSpans: RichTextSpan[]) => {
      if (onTransformBlock) {
        onTransformBlock(block.id, nextKind, nextSpans)
      } else {
        onUpdateBlock(block.id, { kind: nextKind, content: nextSpans }, true)
      }
    },
    onSplitBlock: (before: RichTextSpan[], after: RichTextSpan[]) =>
      onSplitBlock(block.id, before, after),
    onBackspaceAtStart: () => onBackspaceAtStart(block.id),
    onIndent: () => onIndentBlock(block.id),
    onOutdent: () => onOutdentBlock(block.id),
    onFocusPrevBlock: () => onFocusPrevBlock(block.id),
    onFocusNextBlock: () => onFocusNextBlock(block.id),
    onSelectionChange,
    onTriggerSlash,
    onTriggerMention,
    onOpenLinkEditor,
    onOpenDoc,
    onClickComment: () => setCommentsOpen(true),
    onFocusBlock: () => onFocusBlock(block.id),
    registerHandle,
  }

  const renderBlockBody = () => {
    switch (kind.type) {
      case "paragraph":
        return (
          <RichTextInput
            {...commonRichProps}
            placeholder="Type '/' for commands, '@' or '[[' to link..."
            className="py-0.5 text-ink"
          />
        )

      case "heading":
        return (
          <RichTextInput
            {...commonRichProps}
            placeholder={`Heading ${kind.level}`}
            className={HEADING_CLASSES[kind.level] ?? HEADING_CLASSES[3]}
          />
        )

      case "bulletedList": {
        const bulletChar = depth % 3 === 0 ? "•" : depth % 3 === 1 ? "◦" : "▪"
        return (
          <div className="flex items-start gap-2 py-0.5">
            <span
              aria-hidden="true"
              className="mt-0.5 w-4 shrink-0 text-center font-bold text-marker select-none"
            >
              {bulletChar}
            </span>
            <RichTextInput {...commonRichProps} placeholder="List item..." />
          </div>
        )
      }

      case "numberedList":
        return (
          <div className="flex items-start gap-2 py-0.5">
            <span
              aria-hidden="true"
              className="mt-0.5 min-w-[1.5rem] shrink-0 text-end font-type text-sm font-bold text-ink-soft select-none ll-num"
            >
              {formatListNumber(numberedIndex, depth)}
            </span>
            <RichTextInput {...commonRichProps} placeholder="Numbered item..." />
          </div>
        )

      case "todoList":
        return (
          <div className="flex items-start gap-2.5 py-0.5">
            <span className="mt-1 shrink-0">
              <Checkbox
                checked={kind.checked}
                aria-label="Toggle to-do item"
                data-testid={`todo-checkbox-${block.id}`}
                onCheckedChange={(checked) =>
                  onUpdateBlock(
                    block.id,
                    { kind: { ...kind, checked: checked === true } },
                    true,
                  )
                }
              />
            </span>
            <RichTextInput
              {...commonRichProps}
              placeholder="To-do item..."
              className={cn(
                kind.checked && "text-ink-muted line-through decoration-red/70 opacity-75",
              )}
            />
          </div>
        )

      case "quote":
        return (
          <Quote
            data-testid={`quote-block-${block.id}`}
            className="my-1.5 w-full"
          >
            <blockquote className="m-0 border-s-[3.5px] border-marker bg-paper-shade/25 py-1.5 ps-4 pe-2 italic text-ink-soft">
              <RichTextInput {...commonRichProps} placeholder="Write a quote..." />
            </blockquote>
          </Quote>
        )

      case "callout": {
        const toneDef = resolveCalloutTone(kind.tone)
        return (
          <Paper
            stock={toneDef.stock}
            tilt={false}
            data-testid={`callout-block-${block.id}`}
            className={cn(
              "my-2 flex items-start gap-2.5 border px-3.5 py-2.5",
              toneDef.border,
            )}
          >
            <Popover open={calloutPopoverOpen} onOpenChange={setCalloutPopoverOpen}>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  title="Change callout icon & tone"
                  data-testid={`callout-switcher-${block.id}`}
                  className="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-xs text-ink hover:bg-ink/10"
                >
                  <DocIconView icon={kind.icon} size={18} fallback="lightbulb" />
                </button>
              </PopoverTrigger>
              <PopoverContent align="start" className="w-64 p-2.5">
                <div className="flex flex-col gap-2.5">
                  <div>
                    <div className="mb-1 text-xs font-type text-ink-muted">Paper Tone</div>
                    <div className="flex items-center gap-1.5">
                      {CALLOUT_TONES.map((t) => (
                        <button
                          key={t.id}
                          type="button"
                          title={t.label}
                          onClick={() =>
                            onUpdateBlock(
                              block.id,
                              { kind: { ...kind, tone: t.id } },
                              true,
                            )
                          }
                          className={cn(
                            "size-6 rounded-xs border border-ink/35 transition-transform hover:scale-110",
                            t.swatch,
                            toneDef.id === t.id && "ring-2 ring-focus",
                          )}
                        />
                      ))}
                    </div>
                  </div>
                  <div>
                    <div className="mb-1 text-xs font-type text-ink-muted">Icon</div>
                    <div className="grid grid-cols-6 gap-1">
                      {CALLOUT_ICON_OPTIONS.map((opt) => (
                        <button
                          key={opt.value}
                          type="button"
                          title={opt.label}
                          onClick={() => {
                            onUpdateBlock(
                              block.id,
                              { kind: { ...kind, icon: opt.value } },
                              true,
                            )
                            setCalloutPopoverOpen(false)
                          }}
                          className="flex size-8 items-center justify-center rounded-xs text-ink hover:bg-hi/50"
                        >
                          <Icon name={opt.value} size={16} />
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </PopoverContent>
            </Popover>

            <div className="min-w-0 flex-1">
              <RichTextInput {...commonRichProps} placeholder="Callout note..." />
            </div>
          </Paper>
        )
      }

      case "code":
        return (
          <CodeBlockView
            block={block}
            defaultLineNumbers={codeLineNumbers}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "latex":
        return (
          <LatexBlockView
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "divider":
        return (
          <div
            data-testid={`divider-block-${block.id}`}
            tabIndex={0}
            onKeyDown={(e) => {
              if (e.key === "Backspace" || e.key === "Delete") {
                e.preventDefault()
                onDeleteBlock(block.id)
              }
            }}
            className="my-3 py-1.5 outline-none focus-visible:rounded-xs focus-visible:bg-hi/20"
          >
            <Separator variant="pencil" seed={block.id} />
          </div>
        )

      case "image":
        return (
          <ImageBlockView
            workspaceId={workspaceId}
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "attachment":
        return (
          <AttachmentBlockView
            workspaceId={workspaceId}
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "bookmark":
        return (
          <BookmarkBlockView
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "simpleTable":
        return (
          <SimpleTableBlockView
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "database": {
        const dbProps: DatabaseBlockProps = {
          workspaceId,
          docId: doc.id,
          databaseId: kind.databaseId,
          database: databases[kind.databaseId],
          onDatabaseChange,
          onOpenRowDoc: (rowDocId) => onOpenDoc(rowDocId, { openIn: "active" }),
          onConvertToBlocks: onConvertDatabaseToBlocks,
        }
        return (
          <div data-testid={`database-block-wrapper-${block.id}`} className="my-3">
            {renderDatabase ? renderDatabase(dbProps) : <DatabaseBlock {...dbProps} />}
          </div>
        )
      }

      case "embedDoc":
        return (
          <EmbedDocBlockView
            workspaceId={workspaceId}
            block={block}
            allDocs={allDocs}
            currentDocId={doc.id}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
            onOpenDoc={onOpenDoc}
          />
        )

      case "surfaceRef":
        return (
          <SurfaceRefBlockView
            doc={doc}
            allDocs={allDocs}
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
            onOpenDoc={onOpenDoc}
          />
        )

      case "embedWeb":
        return (
          <EmbedWebBlockView
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
          />
        )

      case "noteContainer":
        return (
          <NoteContainerBlockView
            block={block}
            onUpdateBlock={(patch, immediate) => onUpdateBlock(block.id, patch, immediate)}
            onSplitNote={() => onSplitNoteHere(block.id)}
          >
            {block.children.length > 0 ? (
              renderChildren(block, depth + 1)
            ) : (
              <button
                type="button"
                onClick={() => onInsertBlockInsideContainer(block.id)}
                className="flex w-full items-center gap-1.5 rounded-xs border border-dashed border-pencil-mark/50 px-3 py-2 text-xs text-ink-muted hover:border-ink hover:bg-hi/20 hover:text-ink"
              >
                <Icon name="plus" size={13} />
                Add content inside note card...
              </button>
            )}
          </NoteContainerBlockView>
        )
    }
  }

  const unresolvedComments = blockComments.filter((c) => !c.resolved)

  return (
    <div
      data-testid={`block-item-${block.id}`}
      data-block-kind={kind.type}
      onDragOver={(e) => {
        e.preventDefault()
        const rect = e.currentTarget.getBoundingClientRect()
        const pos = e.clientY < rect.top + rect.height / 2 ? "before" : "after"
        onDragOverBlock(block.id, pos)
      }}
      onDrop={(e) => {
        e.preventDefault()
        e.stopPropagation()
        const rect = e.currentTarget.getBoundingClientRect()
        const pos = e.clientY < rect.top + rect.height / 2 ? "before" : "after"
        onDropOnBlock(block.id, pos)
      }}
      className={cn(
        "group/block relative rounded-xs transition-colors",
        isSelected && "bg-hi/35 ring-1 ring-ink-you/60",
        isHighlightedFlash && "bg-hi/60 ring-2 ring-marker",
      )}
    >
      {/* Drag drop target indicator lines */}
      {dragOverPosition === "before" && (
        <div className="pointer-events-none absolute inset-x-0 -top-0.5 z-10 h-0.5 bg-focus" />
      )}
      {dragOverPosition === "after" && (
        <div className="pointer-events-none absolute inset-x-0 -bottom-0.5 z-10 h-0.5 bg-focus" />
      )}

      <div className="flex items-start gap-1">
        {/* Left Gutter: Collapse Triangle + Drag Handle / Block Menu */}
        <div className="flex shrink-0 items-center gap-0.5 pt-1 select-none">
          {/* Block Drag Handle + Action Menu */}
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                draggable
                data-testid="block-drag-handle"
                title="Drag to reorder · Click for block actions · Shift+Click to multi-select"
                onClick={(e) => {
                  if (e.shiftKey) {
                    e.preventDefault()
                    e.stopPropagation()
                    onToggleSelectBlock(block.id, true)
                  }
                }}
                onDragStart={(e) => {
                  e.dataTransfer.effectAllowed = "move"
                  e.dataTransfer.setData("text/plain", block.id)
                  onDragStartBlock(block.id)
                }}
                onDragEnd={onDragEndBlock}
                className={cn(
                  "flex size-6 cursor-grab items-center justify-center rounded-xs text-ink-muted transition-opacity active:cursor-grabbing",
                  "opacity-35 hover:bg-hi/40 hover:text-ink hover:opacity-100 group-hover/block:opacity-100",
                  isSelected && "bg-ink-you/15 text-ink-you opacity-100",
                )}
              >
                <Icon name="grip-vertical" size={14} />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-56">
              <DropdownMenuSub>
                <DropdownMenuSubTrigger>
                  <Icon name="pencil" size={14} />
                  Turn Into
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent className="w-48">
                  {TURN_INTO_LIST.map((opt) => (
                    <DropdownMenuItem
                      key={opt.label}
                      onSelect={() => onUpdateBlock(block.id, { kind: opt.kind }, true)}
                    >
                      <Icon name={opt.icon} size={14} />
                      {opt.label}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuSubContent>
              </DropdownMenuSub>

              <DropdownMenuItem onSelect={() => onToggleSelectBlock(block.id, true)}>
                <Icon name="square-check" size={14} />
                {isSelected ? "Deselect Block" : "Select Block"}
              </DropdownMenuItem>

              <DropdownMenuItem onSelect={() => onDuplicateBlock(block.id)}>
                <Icon name="copy" size={14} />
                Duplicate
              </DropdownMenuItem>

              <DropdownMenuItem onSelect={() => void handleCopyBlockLink()}>
                <Icon name={copiedLink ? "check" : "link"} size={14} />
                {copiedLink ? "Copied Block Link" : "Copy Block Link"}
              </DropdownMenuItem>

              <DropdownMenuSeparator />

              <DropdownMenuItem onSelect={() => onMoveBlockRelative(block.id, "up")}>
                <Icon name="arrow-up" size={14} />
                Move Up
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => onMoveBlockRelative(block.id, "down")}>
                <Icon name="arrow-down" size={14} />
                Move Down
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => onIndentBlock(block.id)}>
                <Icon name="chevrons-right" size={14} />
                Indent
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => onOutdentBlock(block.id)}>
                <Icon name="chevrons-left" size={14} />
                Outdent
              </DropdownMenuItem>

              <DropdownMenuSeparator />

              <DropdownMenuItem onSelect={() => void onConvertToDatabase([block.id])}>
                <Icon name="table" size={14} />
                Convert to Database
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => onSplitNoteHere(block.id)}>
                <Icon name="book-open" size={14} />
                Split Note Here (Slicer)
              </DropdownMenuItem>

              <DropdownMenuSeparator />

              <DropdownMenuItem
                variant="destructive"
                onSelect={() => onDeleteBlock(block.id)}
              >
                <Icon name="trash" size={14} />
                Delete Block
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>

          {/* Collapse triangle for headings and nested lists */}
          {showCollapseBtn ? (
            <button
              type="button"
              aria-label={isCollapsed ? "Expand section" : "Collapse section"}
              data-testid={`collapse-toggle-${block.id}`}
              onClick={toggleCollapse}
              className="flex size-5 items-center justify-center rounded-xs text-ink-muted hover:bg-hi/40 hover:text-ink"
            >
              <Icon name={isCollapsed ? "chevron-right" : "chevron-down"} size={13} />
            </button>
          ) : (
            <span className="w-2 shrink-0" />
          )}
        </div>

        {/* Main Block Body */}
        <div className="min-w-0 flex-1">{renderBlockBody()}</div>

        {/* Right Margin Comment Indicator */}
        {blockComments.length > 0 && (
          <div className="shrink-0 pt-1">
            <Popover open={commentsOpen} onOpenChange={setCommentsOpen}>
              <PopoverTrigger asChild>
                <button
                  type="button"
                  data-testid={`block-comments-btn-${block.id}`}
                  title={`${unresolvedComments.length} open margin comment(s)`}
                  className="inline-flex items-center gap-1 rounded-xs border border-hi-deep/50 bg-sticky-yellow/80 px-1.5 py-0.5 text-xs font-bold text-ink hover:bg-hi"
                >
                  <Icon name="message-square" size={12} />
                  <span>{unresolvedComments.length || blockComments.length}</span>
                </button>
              </PopoverTrigger>
              <PopoverContent align="end" className="w-80 p-3">
                <div className="flex max-h-72 flex-col gap-2.5 overflow-y-auto">
                  <div className="text-xs font-type font-bold text-ink-muted">
                    Margin Comments ({blockComments.length})
                  </div>
                  {blockComments.map((c) => (
                    <div
                      key={c.id}
                      className={cn(
                        "rounded-xs border border-line-soft bg-paper p-2 text-xs",
                        c.resolved && "opacity-60",
                      )}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-bold text-ink">{c.author}</span>
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() => void onResolveComment(c.id, !c.resolved)}
                            className="text-[11px] text-ink-you hover:underline"
                          >
                            {c.resolved ? "Reopen" : "Resolve"}
                          </button>
                          <button
                            type="button"
                            aria-label="Delete comment"
                            onClick={() => void onDeleteComment(c.id)}
                            className="text-ink-muted hover:text-red"
                          >
                            <Icon name="trash" size={11} />
                          </button>
                        </div>
                      </div>
                      {c.anchorQuote && (
                        <div className="my-1 border-s-2 border-hi-deep ps-1.5 italic text-ink-muted">
                          &ldquo;{c.anchorQuote}&rdquo;
                        </div>
                      )}
                      <p className="mt-1 whitespace-pre-wrap text-ink">{c.body}</p>
                      {c.replies.length > 0 && (
                        <div className="mt-1.5 space-y-1 border-t border-line-soft/60 pt-1.5">
                          {c.replies.map((r) => (
                            <div key={r.id} className="text-[11px]">
                              <span className="font-bold text-ink">{r.author}: </span>
                              <span className="text-ink-soft">{r.body}</span>
                            </div>
                          ))}
                        </div>
                      )}
                      {!c.resolved && (
                        <form
                          className="mt-2 flex gap-1"
                          onSubmit={async (e) => {
                            e.preventDefault()
                            const text = (replyDrafts[c.id] ?? "").trim()
                            if (!text) return
                            await onReplyComment(c.id, text)
                            setReplyDrafts((prev) => ({ ...prev, [c.id]: "" }))
                          }}
                        >
                          <input
                            type="text"
                            value={replyDrafts[c.id] ?? ""}
                            onChange={(e) =>
                              setReplyDrafts((prev) => ({ ...prev, [c.id]: e.target.value }))
                            }
                            placeholder="Reply..."
                            className="h-6 flex-1 rounded-xs border border-pencil-mark/60 bg-slip px-1.5 text-xs text-ink outline-none focus:border-focus"
                          />
                          <Button type="submit" size="xs" variant="secondary">
                            Send
                          </Button>
                        </form>
                      )}
                    </div>
                  ))}
                </div>
              </PopoverContent>
            </Popover>
          </div>
        )}
      </div>

      {/* Nested Children (for lists, headings with explicit children, etc.; noteContainer renders its own children) */}
      {kind.type !== "noteContainer" && !isCollapsed && block.children.length > 0 && (
        <div className="ms-6 border-s border-line-soft/50 ps-2">
          {renderChildren(block, depth + 1)}
        </div>
      )}

      {/* Collapsed indicator badge for collapsed headings */}
      {isHeading && isCollapsed && (
        <div className="ms-8 mt-0.5">
          <button
            type="button"
            onClick={toggleCollapse}
            className="inline-flex items-center gap-1 rounded-xs bg-paper-shade/70 px-2 py-0.5 text-xs text-ink-muted hover:bg-hi/40 hover:text-ink"
          >
            <Badge variant="ghost" size="sm">
              Section collapsed — click to expand
            </Badge>
          </button>
        </div>
      )}
    </div>
  )
}, (prev, next) => {
  if (
    prev.block !== next.block ||
    prev.depth !== next.depth ||
    prev.numberedIndex !== next.numberedIndex ||
    prev.isSelected !== next.isSelected ||
    prev.isHighlightedFlash !== next.isHighlightedFlash ||
    prev.dragOverPosition !== next.dragOverPosition ||
    prev.slashOpen !== next.slashOpen ||
    prev.mentionOpen !== next.mentionOpen ||
    prev.codeLineNumbers !== next.codeLineNumbers ||
    prev.allDocs !== next.allDocs ||
    prev.findRanges !== next.findRanges ||
    prev.blockComments !== next.blockComments ||
    prev.doc.id !== next.doc.id
  ) {
    return false
  }
  if (
    next.block.children.length > 0 ||
    next.block.kind.type === "database" ||
    next.block.kind.type === "surfaceRef" ||
    next.block.kind.type === "noteContainer"
  ) {
    return prev.doc === next.doc && prev.databases === next.databases
  }
  return true
})
