import { expect, test } from "@playwright/test"
import { attachHealthGuards, openDocFromSidebar, waitForWorkspaceReady } from "./helpers"

test.describe("01 - Workspace Views & Navigation", () => {
  test("verifies seeded studio, All Docs, Collections, Journals, Tags, Nested Folders, Favorites, Templates, Trash, Knowledge Graph, Multi-Tab & Split View", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // 1. Seeded workspace "My Looseleaf Studio" loads with Welcome doc
    await expect(page.getByTestId("workspace-switcher")).toContainText("My Looseleaf Studio")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Welcome to Looseleaf AFFiNE")
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await health.assertHealthy("initial-load")

    // 2. All Docs: filter, group, sort, display toggle, and "Save as New Collection"
    await page.getByTestId("nav-all-docs").click()
    const allDocsView = page.getByTestId("view-all-docs")
    await expect(allDocsView).toBeVisible()
    await expect(allDocsView).toContainText("Welcome to Looseleaf AFFiNE")
    await expect(allDocsView).toContainText("Architecture Whiteboard")
    await expect(allDocsView).toContainText("Project Roadmap & Tasks")

    // Switch Table <-> Grid display
    await page.getByTestId("all-docs-view-grid").click()
    await page.getByTestId("all-docs-view-table").click()

    // Group by Mode & Sort by Title Asc
    await allDocsView.locator("label", { hasText: "Group:" }).locator("select").selectOption("mode")
    await expect(allDocsView).toContainText("Edgeless Whiteboards")
    await expect(allDocsView).toContainText("Page Documents")

    await allDocsView.locator("label", { hasText: "Sort:" }).locator("select").selectOption("title")
    await allDocsView.locator('button[title="Toggle sort direction"]').click()

    // Filter by search text then clear, then filter by Mode = edgeless
    await page.getByTestId("all-docs-search").fill("Roadmap")
    await expect(allDocsView).toContainText("Project Roadmap & Tasks")
    await expect(allDocsView).not.toContainText("Architecture Whiteboard")
    await page.getByTestId("all-docs-search").fill("")

    await allDocsView.locator('select[aria-label="Filter by mode"]').selectOption("edgeless")
    await expect(allDocsView).toContainText("Architecture Whiteboard")
    await expect(allDocsView).not.toContainText("Welcome to Looseleaf AFFiNE")

    // Save active filters as a Smart Collection
    await page.getByTestId("btn-save-as-collection").click()
    await page.getByTestId("input-save-collection-name").fill("QA Saved Whiteboards")
    await page.getByTestId("btn-confirm-save-collection").click()

    // 3. Collections smart rule evaluation
    const colView = page.getByTestId("view-collection")
    await expect(colView).toBeVisible()
    await expect(colView).toContainText("QA Saved Whiteboards")
    await expect(colView).toContainText("1 matching documents")
    const evaluatedRows = colView.locator("div.cursor-pointer")
    await expect(evaluatedRows).toHaveCount(1)
    await expect(evaluatedRows.first().locator("div.font-bold")).toHaveText("Architecture Whiteboard")
    await expect(page.getByTestId("sidebar")).toContainText("QA Saved Whiteboards")

    // Also verify seeded "Active Work" collection evaluates rules via Rust la-query
    await page.getByTestId("sidebar").locator("button", { hasText: "Active Work" }).first().click()
    await expect(colView).toContainText("Active Work")
    await expect(colView).toContainText("Project Roadmap & Tasks")
    await page.getByTestId("btn-collection-match-mode").click()
    await expect(page.getByTestId("btn-collection-match-mode")).toContainText("ANY rule (OR)")
    await page.getByTestId("btn-collection-match-mode").click()
    await expect(page.getByTestId("btn-collection-match-mode")).toContainText("ALL rules (AND)")
    await health.assertHealthy("collections")

    // 4. Journals calendar + daily doc creation + Jump to Today
    await page.getByTestId("nav-journals").click()
    const journalsView = page.getByTestId("view-journals")
    await expect(journalsView).toBeVisible()
    const dayButtons = journalsView.locator('[data-testid^="journal-day-"]')
    const dayCount = await dayButtons.count()
    expect(dayCount).toBeGreaterThanOrEqual(28)

    // Pick a day cell that is NOT today so we exercise fresh daily journal creation
    const todayBtnText = (await page.getByTestId("btn-jump-to-today").textContent()) ?? ""
    const todayIsoMatch = /\d{4}-\d{2}-\d{2}/.exec(todayBtnText)
    expect(todayIsoMatch).not.toBeNull()
    const todayIso = todayIsoMatch![0]

    const firstDayTestId = await dayButtons.first().getAttribute("data-testid")
    const secondDayTestId = await dayButtons.nth(1).getAttribute("data-testid")
    const targetDayTestId =
      firstDayTestId === `journal-day-${todayIso}` ? secondDayTestId! : firstDayTestId!
    const targetIso = targetDayTestId.replace("journal-day-", "")

    await journalsView.getByTestId(targetDayTestId).click()
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await expect(page.getByTestId("journal-badge")).toContainText(targetIso)

    // Return to Journals and click Jump to Today
    await page.getByTestId("nav-journals").click()
    await expect(journalsView).toBeVisible()
    await page.getByTestId("btn-jump-to-today").click()
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await expect(page.getByTestId("journal-badge")).toContainText(todayIso)
    await health.assertHealthy("journals")

    // 5. Tags view + tag creation
    await page.getByTestId("sidebar").getByRole("button", { name: "Tags", exact: true }).click()
    const tagsView = page.getByTestId("view-tags")
    await expect(tagsView).toBeVisible()
    await tagsView.getByRole("button", { name: /#architecture/ }).click()
    await expect(tagsView).toContainText("Architecture Whiteboard")

    await page.getByTestId("input-new-tag-name").fill("qa-verified")
    await page.getByTestId("btn-create-tag").click()
    await expect(tagsView).toContainText("#qa-verified")
    await expect(page.getByTestId("sidebar")).toContainText("qa-verified")
    await health.assertHealthy("tags")

    // 6. Nested Folders creation
    await page.getByTestId("btn-sidebar-new-folder").click()
    const rootFolderInput = page.getByTestId("sidebar").locator('input[placeholder="Folder name…"]')
    await expect(rootFolderInput).toBeVisible()
    await rootFolderInput.fill("QA Root Folder")
    await rootFolderInput.press("Enter")

    const rootFolderBtn = page.getByTestId("sidebar").locator("button", { hasText: "QA Root Folder" }).first()
    await expect(rootFolderBtn).toBeVisible()
    await rootFolderBtn.click()

    const folderView = page.getByTestId("view-folder")
    await expect(folderView).toBeVisible()
    await expect(folderView).toContainText("QA Root Folder")
    await folderView.getByRole("button", { name: "New Subfolder" }).click()
    await folderView.locator('input[placeholder="Subfolder name…"]').fill("QA Nested Subfolder")
    await folderView.getByRole("button", { name: "Create", exact: true }).click()
    await expect(folderView).toContainText("QA Nested Subfolder")
    const rootFolderRow = page
      .getByTestId("sidebar")
      .locator("div.group", { hasText: "QA Root Folder" })
      .first()
    const expandBtn = rootFolderRow.locator('button[aria-label="Expand folder"]')
    if (await expandBtn.isVisible().catch(() => false)) {
      await expandBtn.click()
    }
    await expect(page.getByTestId("sidebar")).toContainText("QA Nested Subfolder")
    await health.assertHealthy("folders")

    // 7. Favorites pin/unpin
    await openDocFromSidebar(page, "Welcome to Looseleaf AFFiNE")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Welcome to Looseleaf AFFiNE")
    const favBtn = page.getByTestId("btn-favorite-doc")
    await expect(favBtn).toHaveAttribute("title", "Unpin Favorite")
    await favBtn.click()
    await expect(favBtn).toHaveAttribute("title", "Add to Favorites")
    await favBtn.click()
    await expect(favBtn).toHaveAttribute("title", "Unpin Favorite")

    // 8. Templates Gallery apply
    await page.getByTestId("nav-templates").click()
    const templatesView = page.getByTestId("view-templates")
    await expect(templatesView).toBeVisible()
    const cornellCard = templatesView.locator('[data-testid^="template-card-"]', {
      hasText: "Cornell Study Notes",
    })
    await expect(cornellCard).toBeVisible()
    await cornellCard.locator('[data-testid^="btn-use-template-"]').click()
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await expect(page.getByTestId("doc-title-input")).toHaveValue("Cornell Study Notes")
    await health.assertHealthy("templates")

    // 9. Trash move + restore (using newly instantiated Cornell doc)
    await page.getByTestId("btn-doc-actions").click()
    await page.getByRole("menuitem", { name: "Move to Trash" }).click()

    await page.getByTestId("nav-trash").click()
    const trashView = page.getByTestId("view-trash")
    await expect(trashView).toBeVisible()
    await expect(trashView).toContainText("Cornell Study Notes")
    await trashView.locator('[data-testid^="btn-restore-"]').first().click()
    await expect(trashView).toContainText("Trash is clean and empty.")
    await health.assertHealthy("trash")

    // 10. Knowledge Graph renders nodes & edges and opens doc on click
    await page.getByTestId("nav-graph").click()
    const graphView = page.getByTestId("view-graph")
    await expect(graphView).toBeVisible()
    const graphSvg = page.getByTestId("knowledge-graph-svg")
    await expect(graphSvg).toBeVisible()

    const graphNodes = graphSvg.locator("[data-graph-node]")
    expect(await graphNodes.count()).toBeGreaterThanOrEqual(4)
    const graphEdges = graphSvg.locator("path[marker-end]")
    expect(await graphEdges.count()).toBeGreaterThanOrEqual(1)

    const archNode = graphNodes.filter({ hasText: "Architecture Whiteboard" }).first()
    await expect(archNode).toBeVisible()
    await archNode.click()
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Architecture Whiteboard")
    await health.assertHealthy("knowledge-graph")

    // 11. Multi-Tab & Split View toggle
    const tabBar = page.getByTestId("workbench-tab-bar")
    const initialTabCount = await tabBar.locator('[data-testid^="workbench-tab-"]').count()
    await page.getByTestId("btn-new-tab").click()
    await expect(tabBar.locator('[data-testid^="workbench-tab-"]')).toHaveCount(initialTabCount + 1)
    await expect(page.getByTestId("view-all-docs")).toBeVisible()

    // Switch back to first tab, then close the newly opened tab
    await tabBar.locator('[data-testid^="workbench-tab-"]').first().click()
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Architecture Whiteboard")
    await tabBar.locator('[data-testid^="workbench-tab-"]').last().locator('button[aria-label^="Close tab"]').click()
    await expect(tabBar.locator('[data-testid^="workbench-tab-"]')).toHaveCount(initialTabCount)

    // Toggle Split View on, verify dual panes, switch split target, then toggle off
    await page.getByTestId("btn-split-view").click()
    const splitPane = page.getByTestId("split-pane")
    await expect(splitPane).toBeVisible()
    await expect(page.getByTestId("primary-pane")).toBeVisible()
    await splitPane.locator('select[aria-label="Choose split pane document"]').selectOption("__graph__")
    await expect(splitPane.getByTestId("view-graph")).toBeVisible()
    await page.getByTestId("btn-split-view").click()
    await expect(splitPane).toBeHidden()

    await health.assertHealthy("final")
  })
})
