import { useEffect, useState } from "react"
import { toast } from "sonner"

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Callout } from "@/components/ui/callout"
import { Desk } from "@/components/ui/desk"
import { Icon, type IconName } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { StickyNote, StickyNoteContent, StickyNoteFooter, StickyNoteTitle } from "@/components/ui/sticky-note"
import { isTauriRuntime } from "@/api/client"
import type { Theme } from "@/api/types"

const THEMES: ReadonlyArray<{ id: Theme; label: string; icon: IconName }> = [
  { id: "lightDesk", label: "Notebook", icon: "sun" },
  { id: "darkChalkboard", label: "Chalkboard", icon: "moon" },
  { id: "forest", label: "Forest", icon: "map" },
  { id: "zine", label: "Zine", icon: "pencil" },
]

export default function App() {
  const [theme, setTheme] = useState<Theme>("lightDesk")
  const [noteDone, setNoteDone] = useState(false)

  useEffect(() => {
    const root = document.documentElement
    root.classList.toggle("dark", theme === "darkChalkboard")
    if (theme === "forest" || theme === "zine") {
      root.setAttribute("data-theme", theme)
    } else {
      root.removeAttribute("data-theme")
    }
  }, [theme])

  return (
    <Desk objects={["coffee", "pencil", "clips"]} className="min-h-screen px-6 py-10">
      <div className="mx-auto grid max-w-4xl gap-8 md:grid-cols-[minmax(0,1fr)_14rem] md:items-start">
        <Paper stock="paper" rules="ruled" tape="top" className="grid gap-6 p-8">
          <header className="flex flex-wrap items-start justify-between gap-4">
            <div className="grid gap-1">
              <div className="flex items-center gap-2">
                <Icon name="bookmark" size={24} className="text-ink-you" />
                <h1 className="font-script text-4xl leading-none font-bold text-ink">Looseleaf AFFiNE</h1>
              </div>
              <p className="text-base text-ink-muted">
                Local-first notebook, infinite edgeless desk, and relational workspace on hand-drawn paper.
              </p>
            </div>
            <Badge variant="outline">
              <Icon name="sparkles" size={14} />
              <span>{isTauriRuntime() ? "Tauri IPC" : "Local HTTP"}</span>
            </Badge>
          </header>

          <Alert variant="info">
            <Icon name="info" size={16} />
            <AlertTitle>Looseleaf Design System Active</AlertTitle>
            <AlertDescription>
              Offline Kevin Sans &amp; IBM Plex Mono fonts, SVG ink grain masks, all 10 hand-drawn icon batches,
              and accessible Notebook, Dark Chalkboard, Forest, and Zine themes are ready.
            </AlertDescription>
          </Alert>

          <div className="flex flex-wrap items-center gap-2.5">
            {THEMES.map((item) => (
              <Button
                key={item.id}
                size="sm"
                variant={theme === item.id ? "default" : "outline"}
                onClick={() => {
                  setTheme(item.id)
                  toast.success(`Switched desk theme to ${item.label}`)
                }}
              >
                <Icon name={item.icon} size={15} />
                <span>{item.label}</span>
              </Button>
            ))}
          </div>
        </Paper>

        <aside className="flex flex-col items-center gap-3">
          <Callout tone="blue" direction="down">
            try checking off!
          </Callout>
          <StickyNote color="yellow" done={noteDone} onDoneChange={setNoteDone} tilt={-1.2}>
            <StickyNoteTitle>Wave 1A</StickyNoteTitle>
            <StickyNoteContent>Looseleaf kit vendored offline with zero external CDNs.</StickyNoteContent>
            <StickyNoteFooter>Tap corner to check off</StickyNoteFooter>
          </StickyNote>
        </aside>
      </div>
    </Desk>
  )
}
