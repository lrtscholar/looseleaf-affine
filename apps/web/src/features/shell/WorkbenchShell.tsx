import * as React from "react"

import { Button } from "@/components/ui/button"
import { Desk } from "@/components/ui/desk"
import { Icon } from "@/components/ui/icon"
import { Paper } from "@/components/ui/paper"
import { AiCopilotDrawer } from "@/features/ai"
import { ImportExportDialog, QuickSearchPalette } from "@/features/command"
import { CenterPeekModal } from "@/features/shell/CenterPeekModal"
import { DocWorkspacePane } from "@/features/shell/DocWorkspacePane"
import { MobileBottomNav, MobileSidebarSheet, MobileTopBar } from "@/features/shell/MobileShell"
import { AboutModal, NewDocModeModal } from "@/features/shell/NewDocModeModal"
import { OrderPadSidebar } from "@/features/shell/OrderPadSidebar"
import { RightInspectorDrawer } from "@/features/shell/RightInspectorDrawer"
import { TopWorkbenchBar } from "@/features/shell/TopWorkbenchBar"
import { SettingsModal } from "@/features/views"
import { useWorkspace } from "@/store/workspaceStore"

export function WorkbenchShell(): React.JSX.Element {
  const {
    loading,
    error,
    docs,
    activeTab,
    splitPane,
    sidebarOpen,
    goBack,
    goForward,
    canGoBack,
    canGoForward,
    closeSplitView,
    openInSplitView,
    refreshWorkspace,
  } = useWorkspace()

  if (loading) {
    return (
      <Desk objects={["coffee", "pencil", "clips"]} className="flex h-dvh w-screen items-center justify-center p-6">
        <Paper stock="paper" tilt={false} className="flex flex-col items-center gap-3 px-8 py-7 text-center">
          <Icon name="loader-circle" size={28} className="animate-spin text-ink-you" />
          <div className="font-script text-3xl leading-none font-bold text-ink">Looseleaf AFFiNE</div>
          <p className="font-hand text-sm text-ink-muted">Opening your local Rust studio…</p>
        </Paper>
      </Desk>
    )
  }

  if (error) {
    return (
      <Desk objects={["coffee", "pencil", "clips"]} className="flex h-dvh w-screen items-center justify-center p-6">
        <Paper stock="paper" tilt={false} className="flex max-w-md flex-col items-center gap-3 p-7 text-center">
          <Icon name="triangle-alert" size={28} className="text-destructive" />
          <h1 className="font-script text-2xl font-bold text-ink">Unable to connect to local engine</h1>
          <p className="font-hand text-sm text-ink-soft">{error}</p>
          <Button size="sm" onClick={() => void refreshWorkspace()}>
            <Icon name="rotate-cw" size={14} />
            <span>Retry</span>
          </Button>
        </Paper>
      </Desk>
    )
  }

  const primaryTarget = activeTab?.target ?? { kind: "all-docs" as const }
  const splitDocId = splitPane.target?.kind === "doc" ? splitPane.target.docId : ""

  return (
    <Desk
      objects={["coffee", "pencil", "clips"]}
      className="flex h-dvh w-screen overflow-hidden"
      data-testid="workbench-shell"
    >
      {/* Desktop Collapsible Order-Pad Sidebar */}
      {sidebarOpen && (
        <div className="hidden h-full md:flex">
          <OrderPadSidebar />
        </div>
      )}

      {/* Mobile Slide-Over Sheet Sidebar */}
      <MobileSidebarSheet />

      {/* Center Workbench Column */}
      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <TopWorkbenchBar />
        <MobileTopBar />

        {/* Main Workspace + Optional Split View */}
        <main className="flex min-h-0 flex-1 overflow-hidden">
          <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden" data-testid="primary-pane">
            <DocWorkspacePane target={primaryTarget} isPrimary={true} />
          </div>

          {splitPane.open && splitPane.target && (
            <div
              className="hidden min-h-0 min-w-0 flex-1 flex-col overflow-hidden border-l-2 border-line bg-desk/50 md:flex"
              data-testid="split-pane"
            >
              {/* Split Pane Mini Header */}
              <div className="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-line-soft bg-slip/95 px-2.5 text-xs">
                <div className="flex min-w-0 items-center gap-1">
                  <button
                    type="button"
                    disabled={!canGoBack("split")}
                    onClick={() => goBack("split")}
                    className="rounded p-1 text-ink-soft hover:bg-paper-shade disabled:opacity-35"
                    aria-label="Split pane back"
                  >
                    <Icon name="arrow-left" size={13} />
                  </button>
                  <button
                    type="button"
                    disabled={!canGoForward("split")}
                    onClick={() => goForward("split")}
                    className="rounded p-1 text-ink-soft hover:bg-paper-shade disabled:opacity-35"
                    aria-label="Split pane forward"
                  >
                    <Icon name="arrow-right" size={13} />
                  </button>

                  <select
                    aria-label="Choose split pane document"
                    value={splitDocId}
                    onChange={(e) => {
                      if (e.target.value === "__all__") {
                        openInSplitView({ kind: "all-docs" })
                      } else if (e.target.value === "__graph__") {
                        openInSplitView({ kind: "graph" })
                      } else if (e.target.value) {
                        openInSplitView({ kind: "doc", docId: e.target.value })
                      }
                    }}
                    className="h-6 max-w-[210px] rounded border border-line-soft bg-paper px-2 font-hand text-xs font-bold text-ink"
                  >
                    <option value="__all__">All Docs</option>
                    <option value="__graph__">Knowledge Graph</option>
                    {docs
                      .filter((d) => !d.isTemplate)
                      .map((d) => (
                        <option key={d.id} value={d.id}>
                          {d.title || "Untitled"}
                        </option>
                      ))}
                  </select>
                </div>

                <button
                  type="button"
                  onClick={closeSplitView}
                  title="Close Split View"
                  className="rounded p-1 text-ink-muted hover:bg-paper-shade hover:text-ink"
                  aria-label="Close split view"
                >
                  <Icon name="x" size={14} />
                </button>
              </div>

              <div className="min-h-0 flex-1 overflow-hidden">
                <DocWorkspacePane target={splitPane.target} isPrimary={false} />
              </div>
            </div>
          )}
        </main>

        <MobileBottomNav />
      </div>

      {/* Right Inspector & AI Copilot Drawers */}
      <RightInspectorDrawer />
      <AiCopilotDrawer />

      {/* Global Overlays & Modals */}
      <CenterPeekModal />
      <QuickSearchPalette />
      <SettingsModal />
      <ImportExportDialog />
      <NewDocModeModal />
      <AboutModal />
    </Desk>
  )
}
