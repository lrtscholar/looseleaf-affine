import { invoke } from "@tauri-apps/api/core"
import type {
  AgentActionHint,
  AgentExecutionResult,
  AiConfig,
  AiFeedbackEvent,
  AiFeedbackRating,
  AiStatus,
  BlobData,
  BlobMeta,
  DatabaseId,
  DatabaseVerificationResult,
  DetectedProvider,
  DocId,
  ErrorCode,
  HealthInfo,
  MarginReviewResult,
  RagAnswer,
  ReindexStats,
  RpcData,
  RpcDataByKind,
  RpcDataKind,
  RpcRequest,
  RpcResponse,
  WorkspaceId,
} from "@/api/types"

export class RpcClientError extends Error {
  readonly code: ErrorCode | string
  readonly details?: unknown

  constructor(code: ErrorCode | string, message: string, details?: unknown) {
    super(message)
    this.name = "RpcClientError"
    this.code = code
    this.details = details
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
}

/**
 * Send a typed `RpcRequest` via Tauri v2 IPC (`invoke("la_rpc", { request })`)
 * when running inside the desktop shell, or via `POST /api/rpc` when running
 * against local `la-server`.
 */
export async function rpcCall(request: RpcRequest): Promise<RpcData> {
  let response: RpcResponse

  if (isTauriRuntime()) {
    response = await invoke<RpcResponse>("la_rpc", { request })
  } else {
    const res = await fetch("/api/rpc", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
      },
      body: JSON.stringify(request),
    })

    if (!res.ok) {
      let parsed: Extract<RpcResponse, { status: "error" }> | undefined
      try {
        const body = (await res.json()) as Partial<RpcResponse>
        if (body && body.status === "error" && typeof body.message === "string") {
          parsed = body as Extract<RpcResponse, { status: "error" }>
        }
      } catch {
        // Non-JSON error body
      }
      if (parsed) {
        throw new RpcClientError(parsed.code, parsed.message, parsed.details)
      }
      throw new RpcClientError(
        "internalError",
        `RPC request "${request.op}" failed with HTTP ${res.status} ${res.statusText}`,
      )
    }

    response = (await res.json()) as RpcResponse
  }

  if (response.status === "error") {
    throw new RpcClientError(response.code, response.message, response.details)
  }

  return response.data
}

/**
 * Send an `RpcRequest` and assert/narrow the returned `RpcData` discriminator.
 */
export async function rpcExpect<K extends RpcDataKind>(
  request: RpcRequest,
  expectedKind: K,
): Promise<RpcDataByKind<K>> {
  const data = await rpcCall(request)
  if (data.kind !== expectedKind) {
    throw new RpcClientError(
      "internalError",
      `Expected RPC payload kind "${expectedKind}" for "${request.op}", received "${data.kind}"`,
    )
  }
  return data as RpcDataByKind<K>
}

/**
 * Check backend health via `la_rpc` `ping` in Tauri or `GET /api/health` on local HTTP.
 */
export async function getHealth(): Promise<HealthInfo> {
  if (isTauriRuntime()) {
    const res = await rpcExpect({ op: "ping" }, "health")
    return res.value
  }
  const res = await fetch("/api/health")
  if (!res.ok) {
    throw new RpcClientError("internalError", `Health check failed with HTTP ${res.status}`)
  }
  return (await res.json()) as HealthInfo
}

/**
 * Build a local HTTP URL for a content-addressed blob served by `la-server` (`GET /blobs/:hash`).
 */
export function getBlobUrl(hash: string, workspaceId?: WorkspaceId): string {
  const base = `/blobs/${encodeURIComponent(hash)}`
  return workspaceId ? `${base}?workspaceId=${encodeURIComponent(workspaceId)}` : base
}

/**
 * Fetch a blob's base64 payload via Tauri IPC (`la_get_blob_base64`) or HTTP (`GET /blobs/:hash`).
 */
export async function getBlobBase64(workspaceId: WorkspaceId, hash: string): Promise<BlobData> {
  if (isTauriRuntime()) {
    return invoke<BlobData>("la_get_blob_base64", { workspaceId, hash })
  }
  const res = await fetch(getBlobUrl(hash, workspaceId))
  if (!res.ok) {
    throw new RpcClientError(
      res.status === 404 ? "notFound" : "ioError",
      `Failed to fetch blob "${hash}" (HTTP ${res.status})`,
    )
  }
  const buf = new Uint8Array(await res.arrayBuffer())
  return {
    meta: {
      hash,
      workspaceId: res.headers.get("X-Workspace-Id") ?? workspaceId,
      filename: res.headers.get("X-Filename") ?? hash,
      mime: res.headers.get("Content-Type") ?? "application/octet-stream",
      sizeBytes: buf.byteLength,
      createdAt: new Date().toISOString(),
    },
    dataBase64: uint8ToBase64(buf),
  }
}

/**
 * Upload a binary blob via Tauri IPC (`la_upload_blob`) or HTTP (`POST /blobs` multipart/form-data).
 */
export async function uploadBlob(
  workspaceId: WorkspaceId,
  file: File | Blob,
  options?: { filename?: string; mime?: string },
): Promise<BlobMeta> {
  const filename = options?.filename ?? (file instanceof File ? file.name : "blob")
  const mime =
    options?.mime ?? (file instanceof File && file.type ? file.type : "application/octet-stream")

  if (isTauriRuntime()) {
    const bytes = new Uint8Array(await file.arrayBuffer())
    return invoke<BlobMeta>("la_upload_blob", {
      workspaceId,
      filename,
      mime,
      dataBase64: uint8ToBase64(bytes),
    })
  }

  const form = new FormData()
  form.append("workspaceId", workspaceId)
  form.append("file", file, filename)

  const res = await fetch("/blobs", {
    method: "POST",
    body: form,
  })

  if (!res.ok) {
    throw new RpcClientError(
      "ioError",
      `Blob upload failed with HTTP ${res.status} ${res.statusText}`,
    )
  }

  return (await res.json()) as BlobMeta
}

function uint8ToBase64(bytes: Uint8Array): string {
  let binary = ""
  const chunkSize = 0x8000
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize))
  }
  return btoa(binary)
}

/**
 * Typed convenience helpers for the 10 Phase 2 Local AI / RAG / Agent RPC operations.
 */
export const aiRpc = {
  async getAiStatus(workspaceId: WorkspaceId): Promise<AiStatus> {
    const res = await rpcExpect({ op: "getAiStatus", params: { workspaceId } }, "aiStatus")
    return res.value
  },

  async updateAiConfig(workspaceId: WorkspaceId, config: AiConfig): Promise<AiConfig> {
    const res = await rpcExpect(
      { op: "updateAiConfig", params: { workspaceId, config } },
      "aiConfig",
    )
    return res.value
  },

  async discoverLocalProviders(): Promise<DetectedProvider[]> {
    const res = await rpcExpect(
      { op: "discoverLocalProviders", params: {} },
      "detectedProviders",
    )
    return res.value
  },

  async reindexEmbeddings(workspaceId: WorkspaceId): Promise<ReindexStats> {
    const res = await rpcExpect(
      { op: "reindexEmbeddings", params: { workspaceId } },
      "reindexStats",
    )
    return res.value
  },

  async hybridRagQuery(params: {
    workspaceId: WorkspaceId
    query: string
    scopeDocId?: DocId | null
    limit?: number | null
  }): Promise<RagAnswer> {
    const res = await rpcExpect({ op: "hybridRagQuery", params }, "ragAnswer")
    return res.value
  },

  async runAgentAction(params: {
    workspaceId: WorkspaceId
    docId?: DocId | null
    prompt: string
    actionHint?: AgentActionHint | null
    confirmed?: boolean
  }): Promise<AgentExecutionResult> {
    const res = await rpcExpect({ op: "runAgentAction", params }, "agentExecutionResult")
    return res.value
  },

  async runMarginReview(workspaceId: WorkspaceId, docId: DocId): Promise<MarginReviewResult> {
    const res = await rpcExpect(
      { op: "runMarginReview", params: { workspaceId, docId } },
      "marginReviewResult",
    )
    return res.value
  },

  async verifyDatabase(
    workspaceId: WorkspaceId,
    databaseId: DatabaseId,
  ): Promise<DatabaseVerificationResult> {
    const res = await rpcExpect(
      { op: "verifyDatabase", params: { workspaceId, databaseId } },
      "databaseVerificationResult",
    )
    return res.value
  },

  async submitAiFeedback(params: {
    workspaceId: WorkspaceId
    interactionId: string
    rating: AiFeedbackRating
    reasonTag?: string | null
    note?: string | null
    prompt: string
    outputSummary: string
  }): Promise<AiFeedbackEvent> {
    const res = await rpcExpect({ op: "submitAiFeedback", params }, "aiFeedbackEvent")
    return res.value
  },

  async listAiFeedback(workspaceId: WorkspaceId, limit?: number | null): Promise<AiFeedbackEvent[]> {
    const res = await rpcExpect(
      { op: "listAiFeedback", params: { workspaceId, limit } },
      "aiFeedbackList",
    )
    return res.value
  },
}
