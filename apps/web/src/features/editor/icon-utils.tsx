import * as React from "react"
import { Icon } from "@/components/ui/icon"
import { Sticker } from "@/components/ui/sticker"
import { icons, resolveIconName, type IconName } from "@/lib/ink/art/icons"
import { stickers, type StickerName } from "@/lib/ink/art/stickers"
import { cn } from "@/lib/utils"

/**
 * Maps legacy/seeded icon names (e.g. from Rust starter data) onto strictly verified
 * registered Looseleaf IconNames so `<Icon />` never renders `data-missing`.
 */
const SAFE_ICON_FALLBACKS: Record<string, IconName> = {
  book: "book-open",
  compass: "map",
  kanban: "layout-dashboard",
  database: "table",
  quote: "message-square",
  divider: "minus",
  heading: "file-text",
  todo: "square-check",
  latex: "calculator",
  sigma: "calculator",
  mermaid: "git-branch",
  web: "globe",
  note: "file-text",
  page: "file-text",
  whiteboard: "frame",
  board: "layout-dashboard",
  alert: "triangle-alert",
  warning: "triangle-alert",
  tip: "lightbulb",
  idea: "lightbulb",
  noteCard: "file-text",
}

export function isValidIconName(name: string): name is IconName {
  const resolved = resolveIconName(name)
  return Object.prototype.hasOwnProperty.call(icons, resolved)
}

export function resolveSafeIconName(
  raw: string | null | undefined,
  fallback: IconName = "file-text",
): IconName {
  if (!raw) return fallback
  const trimmed = raw.trim()
  if (!trimmed) return fallback
  if (isValidIconName(trimmed)) {
    return resolveIconName(trimmed) as IconName
  }
  const lower = trimmed.toLowerCase()
  const mapped = SAFE_ICON_FALLBACKS[lower] ?? SAFE_ICON_FALLBACKS[trimmed]
  if (mapped && isValidIconName(mapped)) {
    return mapped
  }
  return fallback
}

export function extractStickerName(raw: string | null | undefined): StickerName | null {
  if (!raw) return null
  const trimmed = raw.trim()
  const candidate = trimmed.startsWith("sticker:") ? trimmed.slice("sticker:".length) : trimmed
  if (Object.prototype.hasOwnProperty.call(stickers, candidate)) {
    return candidate as StickerName
  }
  return null
}

export function isEmojiString(raw: string | null | undefined): boolean {
  if (!raw) return false
  const trimmed = raw.trim()
  if (!trimmed || trimmed.length > 12) return false
  // True if string contains non-ASCII pictorial characters and is not a registered icon or sticker
  if (/^[a-zA-Z0-9_:-]+$/.test(trimmed)) return false
  return /\p{Extended_Pictographic}/u.test(trimmed)
}

export const PICKER_ICON_NAMES: readonly IconName[] = [
  "file-text",
  "book-open",
  "pencil",
  "sparkles",
  "lightbulb",
  "star",
  "heart",
  "bookmark",
  "tag",
  "folder",
  "table",
  "layout-dashboard",
  "layout-grid",
  "frame",
  "calendar",
  "calendar-days",
  "clock",
  "code",
  "terminal",
  "git-branch",
  "calculator",
  "globe",
  "map",
  "house",
  "sun",
  "moon",
  "cloud",
  "flag",
  "bell",
  "bug",
  "shield-check",
  "image",
  "camera",
  "film",
  "music",
  "paperclip",
  "link",
  "message-square",
  "users",
  "inbox",
  "archive",
  "gift",
  "receipt",
  "chart-line",
  "chart-pie",
  "settings",
  "lock",
  "bot",
]

export const PICKER_STICKER_NAMES: readonly StickerName[] = [
  "notebook",
  "highlighter",
  "pencil-cup",
  "desk-lamp",
  "laptop-open",
  "magnifier",
  "rocket",
  "rainbow",
  "sun-shades",
  "cloud-smile",
  "ringed-planet",
  "coffee-to-go",
  "boba-tea",
  "pizza-slice",
  "donut",
  "cupcake",
  "cactus",
  "potted-plant",
  "cat-loaf",
  "sunflower",
  "fox",
  "owl",
  "bee",
  "smiley",
  "party-popper",
  "thumbs-up",
  "thinking-face",
  "fireworks",
  "done",
  "wip",
  "new",
  "ok",
  "wow",
  "stamp-approved",
  "stamp-draft",
  "hundred",
]

export const PICKER_EMOJIS: readonly string[] = [
  "📝",
  "📒",
  "📚",
  "🎨",
  "✏️",
  "📌",
  "💡",
  "✨",
  "🚀",
  "🧭",
  "🗺️",
  "🗓️",
  "📊",
  "🔬",
  "🧪",
  "⚡",
  "🌿",
  "🌻",
  "☕",
  "🍵",
  "🎯",
  "🏆",
  "🧩",
  "🎵",
  "📷",
  "🔖",
  "🏷️",
  "💬",
  "🔒",
  "⭐",
  "❤️",
  "🔥",
]

export const CALLOUT_ICON_OPTIONS: readonly { value: IconName; label: string }[] = [
  { value: "sparkles", label: "Sparkles" },
  { value: "lightbulb", label: "Idea" },
  { value: "info", label: "Info" },
  { value: "triangle-alert", label: "Warning" },
  { value: "octagon-alert", label: "Alert" },
  { value: "circle-check", label: "Success" },
  { value: "flag", label: "Flag" },
  { value: "bookmark", label: "Note" },
  { value: "pencil", label: "Draft" },
  { value: "star", label: "Highlight" },
  { value: "bug", label: "Bug" },
  { value: "bell", label: "Reminder" },
]

export function DocIconView({
  icon,
  size = 20,
  fallback = "file-text",
  className,
}: {
  icon: string | null | undefined
  size?: number
  fallback?: IconName
  className?: string
}) {
  if (isEmojiString(icon)) {
    return (
      <span
        aria-hidden="true"
        className={cn("inline-flex shrink-0 items-center justify-center leading-none select-none", className)}
        style={{ fontSize: Math.max(14, size), width: size, height: size }}
      >
        {icon}
      </span>
    )
  }

  const sticker = extractStickerName(icon)
  if (sticker) {
    return (
      <Sticker
        name={sticker}
        size={Math.max(32, size)}
        rotate={0}
        shadow={false}
        className={cn("inline-block shrink-0", className)}
        style={{ width: size, height: size }}
      />
    )
  }

  return (
    <Icon
      name={resolveSafeIconName(icon, fallback)}
      size={size}
      className={cn("shrink-0", className)}
    />
  )
}
