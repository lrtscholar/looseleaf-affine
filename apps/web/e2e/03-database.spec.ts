import { expect, test } from "@playwright/test"
import {
  attachHealthGuards,
  openDocFromSidebar,
  waitForRpcSettled,
  waitForWorkspaceReady,
} from "./helpers"

test.describe("03 - Multi-View Relational Database", () => {
  test("verifies all 5 views, adds column & row, edits inline, moves Kanban card across lanes, filters/sorts, edits Row Detail Drawer & persists across reload", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // 1. Open "Project Roadmap & Tasks" -> Studio Delivery Tracker
    await openDocFromSidebar(page, "Project Roadmap & Tasks")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Project Roadmap & Tasks")

    const dbBlock = page.getByTestId("db-block").first()
    await expect(dbBlock).toBeVisible()
    await expect(dbBlock.getByTestId("db-title-input")).toHaveValue("Studio Delivery Tracker")

    // 2. Verify all 5 views: Table -> Kanban -> Calendar -> Gallery -> List
    await expect(dbBlock.getByTestId("db-table-view")).toBeVisible()

    await dbBlock.getByTestId("db-view-tab-kanban").click()
    await expect(dbBlock.getByTestId("db-kanban-view")).toBeVisible()

    await dbBlock.getByTestId("db-view-tab-calendar").click()
    await expect(dbBlock.getByTestId("db-calendar-view")).toBeVisible()

    await dbBlock.getByTestId("db-view-tab-gallery").click()
    await expect(dbBlock.getByTestId("db-gallery-view")).toBeVisible()

    // Add 5th view: List view (seeded DB has 4 views; adding List verifies full 5-view parity)
    await dbBlock.getByTestId("db-add-view-btn").click()
    await page.getByTestId("db-add-view-list").click()
    await expect(dbBlock.getByTestId("db-view-tab-list")).toBeVisible()
    await expect(dbBlock.getByTestId("db-list-view")).toBeVisible()
    await health.assertHealthy("5-views")

    // 3. Switch back to Table view, add a new column, add a new row, edit cell inline
    await dbBlock.getByTestId("db-view-tab-table").click()
    await expect(dbBlock.getByTestId("db-table-view")).toBeVisible()

    await dbBlock.getByTestId("db-add-column").click()
    await expect(page.getByTestId("db-add-column-popover")).toBeVisible()
    await page.getByTestId("db-new-column-name").fill("Owner")
    await page.getByTestId("db-col-type-text").click()
    await page.getByTestId("db-confirm-add-column").click()
    await expect(dbBlock.locator('[data-testid^="db-col-header-"]', { hasText: "Owner" })).toBeVisible()

    // Add a new row
    const rows = dbBlock.locator('[data-testid^="db-table-row-"]')
    const beforeRowCount = await rows.count()
    expect(beforeRowCount).toBeGreaterThanOrEqual(6)

    await dbBlock.getByTestId("db-table-add-row").click()
    await expect(rows).toHaveCount(beforeRowCount + 1)

    // Find newly added row (whose title input is empty) and edit inline
    const titleInputs = dbBlock.locator('[data-testid^="db-cell-title-"]')
    let newRowId: string | null = null
    const totalInputs = await titleInputs.count()
    for (let i = 0; i < totalInputs; i++) {
      const inp = titleInputs.nth(i)
      if ((await inp.inputValue()) === "") {
        const testId = await inp.getAttribute("data-testid")
        newRowId = testId!.replace("db-cell-title-", "")
        await inp.fill("QA Database Persistence Task")
        await inp.press("Enter")
        break
      }
    }
    expect(newRowId).not.toBeNull()
    await expect(dbBlock.getByTestId(`db-cell-title-${newRowId}`)).toHaveValue(
      "QA Database Persistence Task",
    )

    // 4. Move a Kanban card across lanes
    await dbBlock.getByTestId("db-view-tab-kanban").click()
    await expect(dbBlock.getByTestId("db-kanban-view")).toBeVisible()

    const todoLane = dbBlock.getByTestId("kanban-lane-todo")
    const inProgressLane = dbBlock.getByTestId("kanban-lane-in-progress")
    await expect(todoLane).toBeVisible()
    await expect(inProgressLane).toBeVisible()

    const cardToMove = todoLane.locator('[data-testid^="kanban-card-"]').first()
    await expect(cardToMove).toBeVisible()
    const cardTestId = await cardToMove.getAttribute("data-testid")
    const movedRowId = cardTestId!.replace("kanban-card-", "")

    await dbBlock.getByTestId(`kanban-move-right-${movedRowId}`).click()
    await expect(inProgressLane.getByTestId(`kanban-card-${movedRowId}`)).toBeVisible()
    await health.assertHealthy("kanban-move")

    // 5. Apply Filter & Sort on Table view
    await dbBlock.getByTestId("db-view-tab-table").click()
    await expect(dbBlock.getByTestId("db-table-view")).toBeVisible()

    // Filter to our newly created task
    await dbBlock.getByTestId("db-filter-btn").click()
    await expect(page.getByTestId("db-filter-popover")).toBeVisible()
    await page.getByTestId("db-add-filter-rule").click()
    const filterRule = page.getByTestId("db-filter-rule-0")
    await expect(filterRule).toBeVisible()
    await filterRule.locator('input[aria-label="Filter value"]').fill("QA Database")
    await page.keyboard.press("Escape")

    await expect(dbBlock.getByTestId("db-filter-chip-0")).toBeVisible()
    await expect(rows).toHaveCount(1)
    await expect(dbBlock.getByTestId(`db-cell-title-${newRowId}`)).toHaveValue(
      "QA Database Persistence Task",
    )

    // Remove filter so all rows return
    await dbBlock.getByTestId("db-filter-chip-0").locator('button[aria-label="Remove filter"]').click()
    await expect(rows).toHaveCount(beforeRowCount + 1)

    // Add a sort rule
    await dbBlock.getByTestId("db-sort-btn").click()
    await expect(page.getByTestId("db-sort-popover")).toBeVisible()
    await page.getByTestId("db-add-sort-rule").click()
    await page.keyboard.press("Escape")
    await expect(dbBlock.getByTestId("db-sort-chip-0")).toBeVisible()

    // 6. Open Row Detail Peek Drawer, verify properties, edit title in drawer
    await dbBlock.getByTestId(`db-row-expand-${newRowId}`).click()
    const drawer = page.getByTestId("db-row-detail-drawer")
    await expect(drawer).toBeVisible()
    await expect(drawer).toContainText("Owner")

    const drawerTitle = drawer.getByTestId("db-drawer-title-input")
    await expect(drawerTitle).toHaveValue("QA Database Persistence Task")
    await drawerTitle.fill("QA Database Persistence Verified")
    await drawerTitle.press("Enter")
    await page.keyboard.press("Escape")
    await expect(drawer).toBeHidden()
    await expect(dbBlock.getByTestId(`db-cell-title-${newRowId}`)).toHaveValue(
      "QA Database Persistence Verified",
    )

    await waitForRpcSettled(page)
    await health.assertHealthy("pre-reload")

    // 7. Full page.reload() persistence verification
    await page.reload({ waitUntil: "domcontentloaded" })
    await expect(page.getByTestId("workbench-shell")).toBeVisible()
    await openDocFromSidebar(page, "Project Roadmap & Tasks")

    const reloadedDb = page.getByTestId("db-block").first()
    await expect(reloadedDb.getByTestId("db-table-view")).toBeVisible()
    await expect(
      reloadedDb.locator('[data-testid^="db-col-header-"]', { hasText: "Owner" }),
    ).toBeVisible()
    await expect(reloadedDb.getByTestId("db-view-tab-list")).toBeVisible()
    await expect(reloadedDb.getByTestId(`db-cell-title-${newRowId}`)).toHaveValue(
      "QA Database Persistence Verified",
    )

    // Verify Kanban card lane move persisted across reload
    await reloadedDb.getByTestId("db-view-tab-kanban").click()
    await expect(
      reloadedDb.getByTestId("kanban-lane-in-progress").getByTestId(`kanban-card-${movedRowId}`),
    ).toBeVisible()

    await health.assertHealthy("post-reload")
  })
})
