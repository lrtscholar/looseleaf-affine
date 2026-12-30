import * as React from "react"

import type { DbRow } from "@/api/types"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { Separator } from "@/components/ui/separator"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import type { DatabaseActions } from "../types"
import { COLUMN_TYPE_MAP, formatIsoTimestamp, getTitleColumn } from "../utils"
import { CellEditor } from "./CellEditor"
import { AddColumnPopover } from "./ColumnConfigPopover"

export interface RowDetailDrawerProps {
  row: DbRow | null
  open: boolean
  onOpenChange: (open: boolean) => void
  actions: DatabaseActions
  canOpenDoc: boolean
}

export function RowDetailDrawer({
  row,
  open,
  onOpenChange,
  actions,
  canOpenDoc,
}: RowDetailDrawerProps) {
  const { database, workspaceId } = actions
  const titleColumn = getTitleColumn(database.columns)
  const propertyColumns = database.columns.filter((c) => c.id !== titleColumn?.id)

  const handleDelete = async () => {
    if (!row) return
    await actions.deleteRow(row.id)
    onOpenChange(false)
  }

  return (
    <Sheet open={open && row !== null} onOpenChange={onOpenChange}>
      <SheetContent
        side="right"
        binding="spiral"
        stock="paper"
        className="flex w-full max-w-lg flex-col gap-0 overflow-hidden sm:max-w-lg"
        data-testid="db-row-detail-drawer"
      >
        {row ? (
          <>
            <SheetHeader className="border-b border-(--ll-line-soft) pb-3">
              <div className="flex items-center gap-2 text-xs text-ink-muted">
                <Icon name="file-text" size={13} className="text-ink-you" />
                <span className="truncate font-semibold">{database.title}</span>
                <span>·</span>
                <span className="font-mono text-[11px]">Record</span>
              </div>

              <SheetTitle className="mt-1">
                {titleColumn ? (
                  <CellEditor
                    workspaceId={workspaceId}
                    row={row}
                    column={titleColumn}
                    variant="drawer"
                    onChange={(val) => actions.updateCell(row.id, titleColumn.id, val)}
                    onAddSelectOption={actions.addSelectOption}
                  />
                ) : (
                  <span>Untitled Record</span>
                )}
              </SheetTitle>

              <SheetDescription className="sr-only">
                Inspect and edit all properties of this database record.
              </SheetDescription>

              <div className="flex flex-wrap items-center gap-2 pt-2">
                {canOpenDoc ? (
                  <Button
                    type="button"
                    size="xs"
                    variant="outline"
                    data-testid="db-row-open-doc"
                    onClick={() => void actions.openRowDoc(row)}
                  >
                    <Icon name="book-open" size={13} />
                    <span>{row.docId ? "Open Linked Page" : "Open as Standalone Page"}</span>
                  </Button>
                ) : null}

                <Button
                  type="button"
                  size="xs"
                  variant="destructive"
                  data-testid="db-row-delete"
                  onClick={() => void handleDelete()}
                >
                  <Icon name="trash" size={13} />
                  <span>Delete Record</span>
                </Button>
              </div>
            </SheetHeader>

            <div className="flex-1 overflow-y-auto px-5 py-4">
              <div className="flex flex-col gap-3">
                {propertyColumns.map((col) => {
                  const meta = COLUMN_TYPE_MAP[col.columnType.type]
                  return (
                    <div
                      key={col.id}
                      className="grid grid-cols-[128px_minmax(0,1fr)] items-start gap-3 border-b border-(--ll-line-soft)/50 pb-2.5"
                      data-testid={`db-drawer-prop-${col.id}`}
                    >
                      <div className="flex items-center gap-1.5 pt-1 text-xs font-semibold text-ink-soft">
                        <Icon name={meta.icon} size={13} className="shrink-0 text-ink-you" />
                        <span className="truncate" title={col.name}>
                          {col.name}
                        </span>
                      </div>
                      <div className="min-w-0">
                        <CellEditor
                          workspaceId={workspaceId}
                          row={row}
                          column={col}
                          variant="drawer"
                          onChange={(val) => actions.updateCell(row.id, col.id, val)}
                          onAddSelectOption={actions.addSelectOption}
                        />
                      </div>
                    </div>
                  )
                })}
              </div>

              <div className="pt-4">
                <AddColumnPopover
                  onAddColumn={actions.addColumn}
                  align="start"
                  trigger={
                    <Button type="button" size="xs" variant="ghost">
                      <Icon name="plus" size={13} />
                      <span>Add Property</span>
                    </Button>
                  }
                />
              </div>
            </div>

            <Separator />

            <div className="flex flex-wrap items-center justify-between gap-2 px-5 py-3 font-mono text-[11px] text-ink-muted">
              <span>Created {formatIsoTimestamp(row.createdAt)}</span>
              <span>Updated {formatIsoTimestamp(row.updatedAt)}</span>
            </div>
          </>
        ) : null}
      </SheetContent>
    </Sheet>
  )
}
