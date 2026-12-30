import * as React from "react"

import { Icon } from "@/components/ui/icon"
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { OrderPadSidebar } from "@/features/shell/OrderPadSidebar"
import { cn } from "@/lib/utils"
import { useWorkspace } from "@/store/workspaceStore"

export function MobileTopBar(): React.JSX.Element {
  const {
    activeWorkspace,
    activeDocId,
    activeDocBundle,
    activeDocMode,
    setMobileDrawerOpen,
    setDocMode,
    inspectorOpen,
    setInspectorOpen,
    aiCopilotOpen,
    toggleAiCopilot,
  } = useWorkspace()

  return (
    <header
      className="flex h-13 shrink-0 items-center justify-between gap-2 border-b border-line-soft bg-slip/95 px-2.5 backdrop-blur-xs md:hidden"
      data-testid="mobile-top-bar"
    >
      <button
        type="button"
        onClick={() => setMobileDrawerOpen(true)}
        aria-label="Open menu"
        data-testid="mobile-menu-btn"
        className="flex size-11 shrink-0 items-center justify-center rounded text-ink hover:bg-paper-shade"
      >
        <Icon name="menu" size={20} />
      </button>

      {activeDocId ? (
        <div
          role="group"
          aria-label="Mobile mode switcher"
          className="inline-flex items-center gap-0.5 rounded-full border-2 border-ink/75 bg-paper p-0.5"
        >
          <button
            type="button"
            onClick={() => void setDocMode(activeDocId, "page")}
            className={cn(
              "inline-flex h-8 items-center gap-1 rounded-full px-3 font-hand text-xs font-bold",
              activeDocMode === "page"
                ? "bg-marker text-primary-foreground"
                : "text-ink-soft",
            )}
          >
            <Icon name="file-text" size={13} />
            <span>Page</span>
          </button>
          <button
            type="button"
            onClick={() => void setDocMode(activeDocId, "edgeless")}
            className={cn(
              "inline-flex h-8 items-center gap-1 rounded-full px-3 font-hand text-xs font-bold",
              activeDocMode === "edgeless"
                ? "bg-marker text-primary-foreground"
                : "text-ink-soft",
            )}
          >
            <Icon name="frame" size={13} />
            <span>Edgeless</span>
          </button>
        </div>
      ) : (
        <span className="truncate font-script text-xl font-bold text-ink">
          {activeDocBundle?.doc.meta.title ?? activeWorkspace?.meta.name ?? "Looseleaf AFFiNE"}
        </span>
      )}

      <div className="flex shrink-0 items-center">
        <button
          type="button"
          onClick={toggleAiCopilot}
          aria-label="Toggle AI Copilot"
          data-testid="mobile-ai-btn"
          className={cn(
            "flex size-10 shrink-0 items-center justify-center rounded",
            aiCopilotOpen ? "bg-sticky-blue/75 text-ink-you" : "text-ink-you hover:bg-paper-shade",
          )}
        >
          <Icon name="sparkles" size={18} />
        </button>
        <button
          type="button"
          onClick={() => setInspectorOpen((v) => !v)}
          aria-label="Toggle document inspector"
          data-testid="mobile-inspector-btn"
          className={cn(
            "flex size-10 shrink-0 items-center justify-center rounded",
            inspectorOpen ? "ll-swipe text-ink" : "text-ink hover:bg-paper-shade",
          )}
        >
          <Icon name="info" size={20} />
        </button>
      </div>
    </header>
  )
}

export function MobileSidebarSheet(): React.JSX.Element {
  const { mobileDrawerOpen, setMobileDrawerOpen } = useWorkspace()

  return (
    <Sheet open={mobileDrawerOpen} onOpenChange={setMobileDrawerOpen}>
      <SheetContent
        side="left"
        stock="pad"
        binding="spiral"
        showCloseButton={true}
        className="w-[84vw] max-w-xs gap-0 p-0"
      >
        <SheetHeader className="sr-only">
          <SheetTitle>Workspace Navigation</SheetTitle>
          <SheetDescription>Browse docs, folders, journals, collections, and tags.</SheetDescription>
        </SheetHeader>
        <div className="h-full overflow-hidden">
          <OrderPadSidebar inDrawer={true} />
        </div>
      </SheetContent>
    </Sheet>
  )
}

export function MobileBottomNav(): React.JSX.Element {
  const { activeTab, openView, setQuickSearchOpen, triggerNewDoc } = useWorkspace()
  const target = activeTab?.target

  return (
    <nav
      aria-label="Mobile navigation"
      data-testid="mobile-bottom-nav"
      className="flex h-15 shrink-0 items-center justify-around border-t border-line-soft bg-pad/95 px-1 pb-[env(safe-area-inset-bottom)] backdrop-blur-xs md:hidden"
    >
      <button
        type="button"
        onClick={() => openView({ kind: "all-docs" })}
        className={cn(
          "flex min-h-11 min-w-12 flex-col items-center justify-center gap-0.5 rounded px-2 font-hand text-[11px] font-bold",
          target?.kind === "all-docs" ? "ll-swipe text-ink" : "text-ink-soft",
        )}
      >
        <Icon name="file-text" size={18} />
        <span>Docs</span>
      </button>

      <button
        type="button"
        onClick={() => openView({ kind: "journals" })}
        className={cn(
          "flex min-h-11 min-w-12 flex-col items-center justify-center gap-0.5 rounded px-2 font-hand text-[11px] font-bold",
          target?.kind === "journals" ? "ll-swipe text-ink" : "text-ink-soft",
        )}
      >
        <Icon name="calendar-days" size={18} />
        <span>Journals</span>
      </button>

      <button
        type="button"
        onClick={() => void triggerNewDoc()}
        data-testid="mobile-fab-new-doc"
        aria-label="New Document"
        className="flex size-12 -translate-y-1.5 items-center justify-center rounded-full border-2 border-ink bg-marker text-primary-foreground shadow-lift active:translate-y-0"
      >
        <Icon name="plus" size={22} />
      </button>

      <button
        type="button"
        onClick={() => openView({ kind: "graph" })}
        className={cn(
          "flex min-h-11 min-w-12 flex-col items-center justify-center gap-0.5 rounded px-2 font-hand text-[11px] font-bold",
          target?.kind === "graph" ? "ll-swipe text-ink" : "text-ink-soft",
        )}
      >
        <Icon name="git-branch" size={18} />
        <span>Graph</span>
      </button>

      <button
        type="button"
        onClick={() => setQuickSearchOpen(true)}
        className="flex min-h-11 min-w-12 flex-col items-center justify-center gap-0.5 rounded px-2 font-hand text-[11px] font-bold text-ink-soft"
      >
        <Icon name="search" size={18} />
        <span>Search</span>
      </button>
    </nav>
  )
}
