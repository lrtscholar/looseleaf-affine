import { rpcExpect } from "@/api/client"
import type {
  DatabaseId,
  DatabaseModel,
  DbCellValue,
  DbColumn,
  DbView,
  Doc,
  QueriedDatabaseView,
  WorkspaceId,
} from "@/api/types"

export async function fetchDatabase(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "getDatabase", params: { workspaceId, databaseId } },
    "database",
  )
  return res.value
}

export async function saveDatabase(
  workspaceId: WorkspaceId,
  database: DatabaseModel,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "updateDatabase", params: { workspaceId, database } },
    "database",
  )
  return res.value
}

export async function addDatabaseColumnRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  column: DbColumn,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "addDatabaseColumn", params: { workspaceId, databaseId, column } },
    "database",
  )
  return res.value
}

export async function updateDatabaseColumnRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  column: DbColumn,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "updateDatabaseColumn", params: { workspaceId, databaseId, column } },
    "database",
  )
  return res.value
}

export async function deleteDatabaseColumnRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  columnId: string,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "deleteDatabaseColumn", params: { workspaceId, databaseId, columnId } },
    "database",
  )
  return res.value
}

export async function addDatabaseRowRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  cells?: Record<string, DbCellValue>,
  createDoc?: boolean,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "addDatabaseRow", params: { workspaceId, databaseId, cells, createDoc } },
    "database",
  )
  return res.value
}

export async function updateDatabaseCellRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  rowId: string,
  columnId: string,
  value: DbCellValue,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "updateDatabaseCell", params: { workspaceId, databaseId, rowId, columnId, value } },
    "database",
  )
  return res.value
}

export async function deleteDatabaseRowRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  rowId: string,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "deleteDatabaseRow", params: { workspaceId, databaseId, rowId } },
    "database",
  )
  return res.value
}

export async function reorderDatabaseRowRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  rowId: string,
  newOrder: number,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "reorderDatabaseRow", params: { workspaceId, databaseId, rowId, newOrder } },
    "database",
  )
  return res.value
}

export async function upsertDatabaseViewRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  view: DbView,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "upsertDatabaseView", params: { workspaceId, databaseId, view } },
    "database",
  )
  return res.value
}

export async function deleteDatabaseViewRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  viewId: string,
): Promise<DatabaseModel> {
  const res = await rpcExpect(
    { op: "deleteDatabaseView", params: { workspaceId, databaseId, viewId } },
    "database",
  )
  return res.value
}

export async function queryDatabaseViewRpc(
  workspaceId: WorkspaceId,
  databaseId: DatabaseId,
  viewId: string,
): Promise<QueriedDatabaseView> {
  const res = await rpcExpect(
    { op: "queryDatabaseView", params: { workspaceId, databaseId, viewId } },
    "queriedDatabaseView",
  )
  return res.value
}

export async function fetchWorkspaceCalendarStart(workspaceId: WorkspaceId): Promise<number> {
  try {
    const res = await rpcExpect(
      { op: "getWorkspace", params: { workspaceId } },
      "workspace",
    )
    return res.value.settings.calendarFirstDayOfWeek ?? 0
  } catch {
    return 0
  }
}

export async function createRowBackingDocRpc(
  workspaceId: WorkspaceId,
  title: string,
): Promise<Doc> {
  const res = await rpcExpect(
    { op: "createDoc", params: { workspaceId, title: title || "Untitled", mode: "page" } },
    "doc",
  )
  return res.value
}
