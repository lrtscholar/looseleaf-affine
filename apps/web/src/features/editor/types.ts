import type React from "react"
import type {
  Block,
  BlockId,
  BlockKind,
  CustomPropertyDef,
  DatabaseModel,
  Doc,
  DocMode,
  DocSummary,
  FontFamily,
  PaperStock,
  Tag,
  TextMarks,
} from "@/api/types"
import type { DatabaseBlockProps } from "@/features/database"
import type { IconName } from "@/lib/ink/art/icons"

export interface PageEditorProps {
  workspaceId: string
  doc: Doc
  databases: Record<string, DatabaseModel>
  allDocs: DocSummary[]
  tags: Tag[]
  customPropertyDefs: CustomPropertyDef[]
  paperStock: PaperStock
  fontFamily: FontFamily
  fontSize: number
  fullWidth: boolean
  displayDocInfo: boolean
  displayBacklinks: boolean
  codeLineNumbers: boolean
  onDocMutated: (doc: Doc, databases?: Record<string, DatabaseModel>) => void
  onOpenDoc: (
    docId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => void
  onCreateLinkedDoc: (title: string) => Promise<Doc>
  onUndo: () => Promise<void>
  onRedo: () => Promise<void>
  canUndo: boolean
  canRedo: boolean
  compactNoteMode?: boolean
  noteContainerBlockId?: string
  renderDatabase?: (props: DatabaseBlockProps) => React.ReactNode
  onScrollToBlockRef?: React.MutableRefObject<((blockId: string) => void) | null>
  onOpenAiCopilot?: () => void
}

export type SlashCategory =
  | "All"
  | "Basic"
  | "Lists"
  | "Code & Math"
  | "Media"
  | "Database"
  | "Embeds"
  | "Date & Actions"

export interface SlashCommandItem {
  id: string
  title: string
  description: string
  category: Exclude<SlashCategory, "All">
  icon: IconName
  keywords: string[]
  shortcut?: string
  kind?: BlockKind
  action?:
    | "insert-database-table"
    | "insert-database-kanban"
    | "insert-database-calendar"
    | "insert-date-today"
    | "insert-date-tomorrow"
    | "insert-date-yesterday"
    | "create-linked-doc"
    | "duplicate-block"
    | "delete-block"
    | "split-note"
    | "open-ai-copilot"
}

export interface TextSelectionState {
  blockId: BlockId
  start: number
  end: number
  selectedText: string
  rect: {
    top: number
    left: number
    width: number
    height: number
  }
  activeMarks: TextMarks
}

export interface SlashTriggerState {
  blockId: BlockId
  triggerOffset: number
  query: string
  rect: { top: number; left: number }
}

export interface MentionTriggerState {
  blockId: BlockId
  trigger: "@" | "[["
  triggerOffset: number
  query: string
  rect: { top: number; left: number }
}

export interface FindMatch {
  blockId: BlockId
  start: number
  end: number
  indexInBlock: number
}

export interface VisibleBlockEntry {
  block: Block
  depth: number
  siblingIndex: number
  numberedIndex: number
}
