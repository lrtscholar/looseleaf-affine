import * as React from "react"
import { toast } from "sonner"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Icon } from "@/components/ui/icon"
import { IndexCard, IndexCardContent, IndexCardFooter, IndexCardHeader, IndexCardTitle } from "@/components/ui/index-card"
import { Paper } from "@/components/ui/paper"
import { DocIcon, formatRelativeDate } from "@/store/iconSafety"
import { useWorkspace } from "@/store/workspaceStore"

export function TemplatesGalleryView(): React.JSX.Element {
  const {
    activeWorkspace,
    templates,
    createDoc,
    openDoc,
    updateSettings,
    trashDoc,
  } = useWorkspace()

  const defaultDocTplId = activeWorkspace?.settings.defaultDocTemplateId ?? null
  const defaultJournalTplId = activeWorkspace?.settings.defaultJournalTemplateId ?? null

  const setDefaultDocTemplate = async (docId: string) => {
    const next = defaultDocTplId === docId ? null : docId
    await updateSettings({ defaultDocTemplateId: next })
    toast.success(next ? "Set as Default New Doc Template" : "Cleared Default New Doc Template")
  }

  const setDefaultJournalTemplate = async (docId: string) => {
    const next = defaultJournalTplId === docId ? null : docId
    await updateSettings({ defaultJournalTemplateId: next })
    toast.success(next ? "Set as Default Journal Template" : "Cleared Default Journal Template")
  }

  return (
    <div className="mx-auto flex w-full max-w-6xl flex-col gap-4 p-4 sm:p-6" data-testid="view-templates">
      <Paper stock="paper" tilt={false} className="flex flex-col gap-5 p-5 sm:p-6">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line-soft pb-3">
          <div className="flex items-center gap-2.5">
            <Icon name="clipboard" size={24} className="text-ink-you" />
            <div>
              <h1 className="font-script text-3xl leading-none font-bold text-ink">
                Templates Gallery
              </h1>
              <p className="text-sm text-ink-muted">
                Reusable page &amp; whiteboard blueprints. Mark any doc as a template in the Inspector.
              </p>
            </div>
          </div>

          <Button
            size="sm"
            onClick={() =>
              void createDoc({
                title: "Untitled Template",
                mode: "page",
                isTemplate: true,
              })
            }
            data-testid="btn-new-template"
          >
            <Icon name="plus" size={14} />
            <span>New Template</span>
          </Button>
        </div>

        {templates.length === 0 ? (
          <div className="flex flex-col items-center gap-2 py-12 text-center text-ink-muted">
            <Icon name="clipboard" size={32} className="opacity-60" />
            <p className="font-hand text-base font-bold text-ink">No templates in this workspace yet.</p>
          </div>
        ) : (
          <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
            {templates.map((tpl) => {
              const isDefaultDoc = defaultDocTplId === tpl.id
              const isDefaultJournal = defaultJournalTplId === tpl.id
              return (
                <IndexCard
                  key={tpl.id}
                  tilt={false}
                  flag={isDefaultDoc ? "sky" : isDefaultJournal ? "grass" : false}
                  className="min-h-60 max-w-none"
                  data-testid={`template-card-${tpl.id}`}
                >
                  <IndexCardHeader>
                    <div className="flex min-w-0 items-center gap-2">
                      <DocIcon
                        icon={tpl.icon}
                        fallback="clipboard"
                        size={18}
                        className="shrink-0 text-ink-you"
                      />
                      <IndexCardTitle className="text-xl">{tpl.title}</IndexCardTitle>
                    </div>
                    <Badge variant="outline" size="sm">
                      {tpl.primaryMode === "edgeless" ? "Edgeless" : "Page"}
                    </Badge>
                  </IndexCardHeader>

                  <IndexCardContent className="flex flex-col gap-2 py-1">
                    <p className="line-clamp-3 text-sm leading-snug text-ink-soft">
                      {tpl.excerpt || "Structured template ready to instantiate."}
                    </p>

                    <div className="flex flex-wrap gap-1">
                      {isDefaultDoc && (
                        <Badge variant="default" size="sm">
                          Default Doc Template
                        </Badge>
                      )}
                      {isDefaultJournal && (
                        <Badge variant="secondary" size="sm">
                          Default Journal Template
                        </Badge>
                      )}
                      {tpl.tags.map((t) => (
                        <Badge key={t} variant="outline" size="sm">
                          #{t}
                        </Badge>
                      ))}
                    </div>
                  </IndexCardContent>

                  <IndexCardFooter className="flex flex-col items-stretch gap-2 pt-2">
                    <div className="flex items-center gap-1.5">
                      <Button
                        size="xs"
                        className="flex-1"
                        onClick={() =>
                          void createDoc({
                            title: tpl.title.replace(/\s*Template$/i, ""),
                            templateId: tpl.id,
                            mode: tpl.primaryMode,
                          })
                        }
                        data-testid={`btn-use-template-${tpl.id}`}
                      >
                        <Icon name="sparkles" size={12} />
                        <span>Use Template</span>
                      </Button>
                      <Button
                        size="xs"
                        variant="outline"
                        onClick={() => openDoc(tpl.id)}
                        title="Edit Template"
                      >
                        <Icon name="pencil" size={12} />
                        <span>Edit</span>
                      </Button>
                      <Button
                        size="icon-xs"
                        variant="ghost"
                        onClick={() => void trashDoc(tpl.id)}
                        title="Move template to Trash"
                      >
                        <Icon name="trash" size={12} />
                      </Button>
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-1 text-[11px] leading-tight">
                      <button
                        type="button"
                        onClick={() => void setDefaultDocTemplate(tpl.id)}
                        className="font-bold text-link hover:underline"
                      >
                        {isDefaultDoc ? "✓ Default Doc" : "Set Default Doc"}
                      </button>
                      <button
                        type="button"
                        onClick={() => void setDefaultJournalTemplate(tpl.id)}
                        className="font-bold text-link hover:underline"
                      >
                        {isDefaultJournal ? "✓ Default Journal" : "Set Default Journal"}
                      </button>
                      <span className="text-ink-muted">{formatRelativeDate(tpl.updatedAt)}</span>
                    </div>
                  </IndexCardFooter>
                </IndexCard>
              )
            })}
          </div>
        )}
      </Paper>
    </div>
  )
}
