import { expect, test } from "@playwright/test"
import { attachHealthGuards, dispatchImeComposition, waitForWorkspaceReady } from "./helpers"

test.use({
  viewport: { width: 412, height: 915 },
  hasTouch: true,
  isMobile: true,
  userAgent:
    "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
})

async function assertNoHorizontalOverflow(page: import("@playwright/test").Page, label: string) {
  const metrics = await page.evaluate(() => ({
    scrollWidth: document.documentElement.scrollWidth,
    clientWidth: document.documentElement.clientWidth,
    innerWidth: window.innerWidth,
  }))
  expect(
    metrics.scrollWidth,
    `[${label}] Horizontal overflow detected: scrollWidth=${metrics.scrollWidth} > innerWidth=${metrics.innerWidth}`,
  ).toBeLessThanOrEqual(metrics.innerWidth + 1)
}

test.describe("06 - Mobile Android 412x915 Responsive Shell, Page IME & Edgeless Touch", () => {
  test("verifies mobile top bar, bottom tab bar, slide-over sidebar, Page editor mobile toolbar + IME, and Edgeless whiteboard with zero horizontal overflow", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // 1. Compact mobile top bar & bottom nav bar (desktop sidebar hidden)
    const topBar = page.getByTestId("mobile-top-bar")
    const bottomNav = page.getByTestId("mobile-bottom-nav")
    await expect(topBar).toBeVisible()
    await expect(bottomNav).toBeVisible()
    await expect(page.getByTestId("sidebar")).toBeHidden()

    await expect(bottomNav).toContainText("Docs")
    await expect(bottomNav).toContainText("Journals")
    await expect(bottomNav).toContainText("Graph")
    await expect(bottomNav).toContainText("Search")
    await expect(page.getByTestId("mobile-fab-new-doc")).toBeVisible()
    await assertNoHorizontalOverflow(page, "mobile-initial")

    // 2. Open slide-over sidebar sheet via mobile menu button
    await page.getByTestId("mobile-menu-btn").click()
    const mobileSidebar = page.getByTestId("mobile-sidebar")
    await expect(mobileSidebar).toBeVisible()
    await expect(mobileSidebar).toContainText("My Looseleaf Studio")

    // Navigate via mobile sidebar to Journals & check overflow
    await mobileSidebar.getByTestId("nav-journals").click()
    await expect(mobileSidebar).toBeHidden()
    await expect(page.getByTestId("view-journals")).toBeVisible()
    await assertNoHorizontalOverflow(page, "mobile-journals")

    // Tap bottom nav Docs, Graph, Search
    await bottomNav.getByRole("button", { name: "Docs" }).click()
    await expect(page.getByTestId("view-all-docs")).toBeVisible()
    await assertNoHorizontalOverflow(page, "mobile-all-docs")

    await bottomNav.getByRole("button", { name: "Graph" }).click()
    await expect(page.getByTestId("view-graph")).toBeVisible()
    await assertNoHorizontalOverflow(page, "mobile-graph")

    await bottomNav.getByRole("button", { name: "Search" }).click()
    await expect(page.getByTestId("command-palette")).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(page.getByTestId("command-palette")).toBeHidden()
    await health.assertHealthy("mobile-nav")

    // 3. Create new Page doc with + FAB, edit with Mobile Formatting Toolbar + Android IME
    await page.getByTestId("mobile-fab-new-doc").click()
    await expect(page.getByTestId("page-editor")).toBeVisible()

    const mobileToolbar = page.getByTestId("mobile-format-toolbar")
    await expect(mobileToolbar).toBeVisible()

    const titleInput = page.getByTestId("doc-title-input")
    await titleInput.fill("Android Mobile Studio Note")
    await titleInput.press("Enter")

    const emptyTarget = page.getByTestId("empty-editor-click-target")
    if (await emptyTarget.isVisible().catch(() => false)) {
      await emptyTarget.click()
    }
    const blockInput = page.locator('[data-slot="rich-text-input"]').first()
    await expect(blockInput).toBeVisible()

    // Android IME composition typing
    await dispatchImeComposition(blockInput, ["a", "an", "android ", "Android 日本語入力"], {
      sendKey229DuringComposition: true,
    })
    await expect(blockInput).toHaveText("Android 日本語入力")

    // Mobile Formatting Toolbar: To-do toggle & Heading cycle & Slash trigger
    await mobileToolbar.getByRole("button", { name: "To-do list" }).click()
    await expect(
      page.locator('[data-block-kind="todoList"]', { hasText: "Android 日本語入力" }),
    ).toBeVisible()

    await mobileToolbar.getByRole("button", { name: "Toggle heading" }).click()
    await expect(
      page.locator('[data-block-kind="heading"]', { hasText: "Android 日本語入力" }),
    ).toBeVisible()

    await assertNoHorizontalOverflow(page, "mobile-page-editor")
    await health.assertHealthy("mobile-page-editor")

    // 4. Open Edgeless Whiteboard on mobile viewport, verify touch controls & zero overflow
    await page.getByTestId("mobile-menu-btn").click()
    await expect(mobileSidebar).toBeVisible()
    await mobileSidebar.locator("button", { hasText: "Architecture Whiteboard" }).first().click()

    const canvas = page.getByTestId("edgeless-canvas")
    await expect(canvas).toBeVisible()
    await expect(page.getByTestId("edgeless-toolbar")).toBeVisible()

    // Verify toolbar stays within 412px mobile viewport width
    const toolbarBox = (await page.getByTestId("edgeless-toolbar").boundingBox())!
    expect(toolbarBox).not.toBeNull()
    expect(toolbarBox.x).toBeGreaterThanOrEqual(-1)
    expect(toolbarBox.x + toolbarBox.width).toBeLessThanOrEqual(413)

    // Use fit-to-screen & touch sticky creation on mobile
    await page.getByTestId("btn-fit-screen").click()
    const beforeStickies = await canvas.getByTestId("edgeless-el-stickyNote").count()
    await page.getByTestId("tool-sticky").click()
    await page.getByTestId("sticky-color-yellow").click()
    const canvasBox = (await canvas.boundingBox())!
    await page.touchscreen.tap(canvasBox.x + canvasBox.width / 2, canvasBox.y + 120)
    await expect(canvas.getByTestId("edgeless-el-stickyNote")).toHaveCount(beforeStickies + 1)

    await assertNoHorizontalOverflow(page, "mobile-edgeless")
    await health.assertHealthy("mobile-edgeless")
  })
})
