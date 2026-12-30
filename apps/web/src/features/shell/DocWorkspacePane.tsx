import * as React from "react"

import type { DatabaseModel, Doc, DocMode } from "@/api/types"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { DatabaseBlock, type DatabaseBlockProps } from "@/features/database"
import { EdgelessCanvas } from "@/features/edgeless"
import { PageEditor } from "@/features/editor"
import {
  AllDocsView,
  CollectionView,
  FolderView,
  JournalsView,
  KnowledgeGraphView,
  TagsView,
  TemplatesGalleryView,
  TrashView,
} from "@/features/views"
import { type ViewTarget, useWorkspace } from "@/store/workspaceStore"

export function DocSurface({
  docId,
  modeOverride,
  focusElementId,
  isPrimary = false,
}: {
  docId: string
  modeOverride?: DocMode
  focusElementId?: string | null
  isPrimary?: boolean
}): React.JSX.Element {
  const {
    activeWorkspaceId,
    activeWorkspace,
    docBundles,
    docs,
    tags,
    onDocMutated,
    openDoc,
    createLinkedDoc,
    undoDoc,
    redoDoc,
    setDocMode,
    presentationRequest,
    scrollToBlockRef,
    setAiCopilotOpen,
  } = useWorkspace()

  const bundle = docBundles[docId]

  if (!activeWorkspaceId || !activeWorkspace) {
    return (
      <div className="flex h-full items-center justify-center p-8 text-ink-muted">
        <Icon name="loader-circle" size={20} className="animate-spin" />
      </div>
    )
  }

  if (!bundle) {
    return (
      <div className="flex h-full items-center justify-center p-8">
        <Paper stock="slip" tilt={false} className="flex items-center gap-2.5 px-5 py-3 text-sm text-ink-soft">
          <Icon name="loader-circle" size={16} className="animate-spin" />
          <span>Opening looseleaf sheet…</span>
        </Paper>
      </div>
    )
  }

  const doc: Doc = bundle.doc
  const settings = activeWorkspace.settings
  const mode: DocMode = modeOverride ?? doc.meta.primaryMode
  const paperStock = doc.meta.paperStock ?? settings.paperStock
  const fullWidth = doc.meta.fullWidth ?? settings.fullWidthDefault
  const customPropertyDefs = activeWorkspace.customProperties
  const darkMode = settings.theme === "darkChalkboard"

  const handleOpenDoc = (
    targetDocId: string,
    opts?: {
      mode?: DocMode
      openIn?: "active" | "new-tab" | "split" | "peek"
      focusElementId?: string
    },
  ) => {
    openDoc(targetDocId, opts)
  }

  const renderDatabaseBlock = (dbProps: DatabaseBlockProps) => (
    <DatabaseBlock
      {...dbProps}
      database={dbProps.database ?? bundle.databases[dbProps.databaseId]}
      onDatabaseChange={(updatedDb: DatabaseModel) => {
        dbProps.onDatabaseChange?.(updatedDb)
        onDocMutated(doc, { ...bundle.databases, [updatedDb.id]: updatedDb })
      }}
      onOpenRowDoc={(rowDocId) => {
        if (dbProps.onOpenRowDoc) {
          dbProps.onOpenRowDoc(rowDocId)
        } else {
          openDoc(rowDocId, { openIn: "peek" })
        }
      }}
    />
  )

  if (mode === "edgeless") {
    return (
      <div className="relative h-full w-full min-h-0 flex-1 overflow-hidden">
        <EdgelessCanvas
          workspaceId={activeWorkspaceId}
          doc={doc}
          databases={bundle.databases}
          allDocs={docs}
          tags={tags}
          customPropertyDefs={customPropertyDefs}
          background={settings.edgelessBackground}
          darkMode={darkMode}
          focusElementId={focusElementId ?? null}
          onDocMutated={onDocMutated}
          onOpenDoc={handleOpenDoc}
          onCreateLinkedDoc={createLinkedDoc}
          onUndo={() => undoDoc(doc.id)}
          onRedo={() => redoDoc(doc.id)}
          canUndo={bundle.canUndo}
          canRedo={bundle.canRedo}
          presentationRequest={isPrimary ? presentationRequest : undefined}
          onSwitchToPageMode={() => void setDocMode(doc.id, "page")}
          renderNoteEditor={(noteBlockId) => (
            <PageEditor
              workspaceId={activeWorkspaceId}
              doc={doc}
              databases={bundle.databases}
              allDocs={docs}
              tags={tags}
              customPropertyDefs={customPropertyDefs}
              paperStock={paperStock}
              fontFamily={settings.fontFamily}
              fontSize={Math.min(13, settings.fontSize)}
              fullWidth={true}
              displayDocInfo={false}
              displayBacklinks={false}
              codeLineNumbers={settings.codeLineNumbers}
              onDocMutated={onDocMutated}
              onOpenDoc={handleOpenDoc}
              onCreateLinkedDoc={createLinkedDoc}
              onUndo={() => undoDoc(doc.id)}
              onRedo={() => redoDoc(doc.id)}
              canUndo={bundle.canUndo}
              canRedo={bundle.canRedo}
              compactNoteMode={true}
              noteContainerBlockId={noteBlockId}
              renderDatabase={(dbProps) => renderDatabaseBlock({ ...dbProps, compact: true })}
            />
          )}
          renderDatabase={(databaseId) => (
            <DatabaseBlock
              workspaceId={activeWorkspaceId}
              docId={doc.id}
              databaseId={databaseId}
              database={bundle.databases[databaseId]}
              onDatabaseChange={(updatedDb) =>
                onDocMutated(doc, { ...bundle.databases, [updatedDb.id]: updatedDb })
              }
              onOpenRowDoc={(rowDocId) => openDoc(rowDocId, { openIn: "peek" })}
              compact={true}
            />
          )}
        />
      </div>
    )
  }

  return (
    <div className="h-full w-full overflow-y-auto">
      <PageEditor
        workspaceId={activeWorkspaceId}
        doc={doc}
        databases={bundle.databases}
        allDocs={docs}
        tags={tags}
        customPropertyDefs={customPropertyDefs}
        paperStock={paperStock}
        fontFamily={settings.fontFamily}
        fontSize={settings.fontSize}
        fullWidth={fullWidth}
        displayDocInfo={settings.displayDocInfo}
        displayBacklinks={settings.displayBacklinks}
        codeLineNumbers={settings.codeLineNumbers}
        onDocMutated={onDocMutated}
        onOpenDoc={handleOpenDoc}
        onCreateLinkedDoc={createLinkedDoc}
        onUndo={() => undoDoc(doc.id)}
        onRedo={() => redoDoc(doc.id)}
        canUndo={bundle.canUndo}
        canRedo={bundle.canRedo}
        renderDatabase={renderDatabaseBlock}
        onScrollToBlockRef={isPrimary ? scrollToBlockRef : undefined}
        onOpenAiCopilot={() => setAiCopilotOpen(true)}
      />
    </div>
  )
}

export function DocWorkspacePane({
  target,
  isPrimary = false,
}: {
  target: ViewTarget
  isPrimary?: boolean
}): React.JSX.Element {
  switch (target.kind) {
    case "doc":
      return (
        <DocSurface
          docId={target.docId}
          modeOverride={target.modeOverride}
          focusElementId={target.focusElementId}
          isPrimary={isPrimary}
        />
      )
    case "all-docs":
      return (
        <div className="h-full w-full overflow-y-auto">
          <AllDocsView
            initialFilterTagId={target.initialFilterTagId}
            initialFolderId={target.initialFolderId}
          />
        </div>
      )
    case "journals":
      return (
        <div className="h-full w-full overflow-y-auto">
          <JournalsView />
        </div>
      )
    case "graph":
      return (
        <div className="h-full w-full overflow-y-auto">
          <KnowledgeGraphView />
        </div>
      )
    case "templates":
      return (
        <div className="h-full w-full overflow-y-auto">
          <TemplatesGalleryView />
        </div>
      )
    case "trash":
      return (
        <div className="h-full w-full overflow-y-auto">
          <TrashView />
        </div>
      )
    case "collection":
      return (
        <div className="h-full w-full overflow-y-auto">
          <CollectionView collectionId={target.collectionId} />
        </div>
      )
    case "tags":
      return (
        <div className="h-full w-full overflow-y-auto">
          <TagsView initialTagId={target.tagId} />
        </div>
      )
    case "folder":
      return (
        <div className="h-full w-full overflow-y-auto">
          <FolderView folderId={target.folderId} />
        </div>
      )
  }
}
