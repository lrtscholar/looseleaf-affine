import * as React from "react"

import { getBlobBase64, getBlobUrl, isTauriRuntime } from "@/api/client"
import type { WorkspaceId } from "@/api/types"
import { Icon } from "@/components/ui/icon"
import { cn } from "@/lib/utils"

const blobDataUrlCache = new Map<string, string>()

export interface BlobImageProps {
  workspaceId: WorkspaceId
  blobHash: string
  alt?: string
  className?: string
  fallbackClassName?: string
}

export function BlobImage({
  workspaceId,
  blobHash,
  alt = "",
  className,
  fallbackClassName,
}: BlobImageProps) {
  const [failed, setFailed] = React.useState(false)
  const [tauriSrc, setTauriSrc] = React.useState<string | null>(() => {
    if (!blobHash) return null
    return blobDataUrlCache.get(`${workspaceId}:${blobHash}`) ?? null
  })

  React.useEffect(() => {
    setFailed(false)
    if (!blobHash || !isTauriRuntime()) return
    const cacheKey = `${workspaceId}:${blobHash}`
    const cached = blobDataUrlCache.get(cacheKey)
    if (cached) {
      setTauriSrc(cached)
      return
    }
    let cancelled = false
    getBlobBase64(workspaceId, blobHash)
      .then((data) => {
        if (cancelled) return
        const url = `data:${data.meta.mime || "image/png"};base64,${data.dataBase64}`
        blobDataUrlCache.set(cacheKey, url)
        setTauriSrc(url)
      })
      .catch(() => {
        if (!cancelled) setFailed(true)
      })
    return () => {
      cancelled = true
    }
  }, [workspaceId, blobHash])

  if (!blobHash || failed) {
    return (
      <div
        className={cn(
          "flex items-center justify-center rounded-sm border border-dashed border-(--ll-line-soft) bg-paper-shade/50 text-ink-muted",
          fallbackClassName ?? className,
        )}
      >
        <Icon name="image" size={16} />
      </div>
    )
  }

  const src = isTauriRuntime() ? tauriSrc : getBlobUrl(blobHash, workspaceId)
  if (!src) {
    return (
      <div
        className={cn(
          "flex items-center justify-center rounded-sm bg-paper-shade/50 text-ink-muted",
          fallbackClassName ?? className,
        )}
      >
        <Icon name="loader-circle" size={14} className="animate-spin" />
      </div>
    )
  }

  return (
    <img
      src={src}
      alt={alt}
      onError={() => setFailed(true)}
      className={cn("object-cover", className)}
    />
  )
}
