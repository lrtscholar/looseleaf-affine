import fs from "node:fs"
import path from "node:path"
import { expect, test } from "@playwright/test"
import {
  attachHealthGuards,
  openDocFromSidebar,
  spawnIsolatedServer,
  waitForWorkspaceReady,
  type IsolatedServerHandle,
} from "./helpers"

const DEFAULT_SCREENSHOT_DIR =
  "/home/antigravity/.gemini/jetski/brain/v1/default/jetski_remote_agents_3p_devbox/e991f8a7-4554-41dd-8ba0-7b3157f3b0c0/screenshots"
const SCREENSHOT_DIR = process.env.LA_SCREENSHOT_DIR || DEFAULT_SCREENSHOT_DIR

test.describe("07 - Deterministic Visual Screenshot Suite (14 Views)", () => {
  let server: IsolatedServerHandle

  test.beforeAll(async () => {
    fs.mkdirSync(SCREENSHOT_DIR, { recursive: true })
    server = await spawnIsolatedServer()
  })

  test.afterAll(async () => {
    if (server) {
      await server.stop()
    }
  })

  test("captures all 14 deterministic Looseleaf AFFiNE screenshots on pristine workspace", async ({
    browser,
  }) => {
    test.setTimeout(90_000)

    // -------------------------------------------------------------------------
    // Part A: Desktop 1440x900 Screenshots (01 through 12)
    // -------------------------------------------------------------------------
    const desktopCtx = await browser.newContext({
      viewport: { width: 1440, height: 900 },
      deviceScaleFactor: 1,
    })
    const page = await desktopCtx.newPage()
    const health = attachHealthGuards(page)

    const capture = async (filename: string) => {
      await page.evaluate(async () => {
        if (document.fonts && document.fonts.ready) {
          await document.fonts.ready
        }
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
      })
      await health.assertHealthy(filename)
      await page.screenshot({
        path: path.join(SCREENSHOT_DIR, filename),
        animations: "disabled",
      })
    }

    await waitForWorkspaceReady(page, server.baseUrl)

    // 01: Welcome Page on Light Desk
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Welcome to Looseleaf AFFiNE")
    await expect(page.getByTestId("page-editor")).toBeVisible()
    // Ensure KaTeX/Mermaid inside Welcome page have finished rendering if present
    const welcomeMermaid = page.locator('[data-testid^="code-live-preview-"] svg').first()
    if (await page.locator('[data-testid^="code-live-preview-"]').count()) {
      await expect(welcomeMermaid).toBeVisible({ timeout: 15_000 })
    }
    await capture("01-page-light.png")

    // 02: Architecture Whiteboard (Mindmap, Shapes, Connectors, Stickies, Frames)
    await openDocFromSidebar(page, "Architecture Whiteboard")
    await expect(page.getByTestId("edgeless-canvas")).toBeVisible()
    await expect(page.getByTestId("edgeless-el-mindmap")).toBeVisible()
    await expect(page.getByTestId("edgeless-el-shape").first()).toBeVisible()
    await page.getByTestId("btn-fit-screen").click()
    // Wait for smooth camera animation (380ms) to finish cleanly before capture
    await expect(page.getByTestId("edgeless-el-frame")).toHaveCount(2)
    await page.evaluate(
      () => new Promise((r) => setTimeout(r, 450)),
    )
    await capture("02-edgeless-light.png")

    // 03: Full-screen Presentation Slide Mode
    await page.getByTestId("btn-presentation").click()
    await expect(page.getByTestId("presentation-overlay")).toBeVisible()
    await expect(page.getByTestId("presentation-overlay")).toContainText("1 / 2")
    await page.evaluate(
      () => new Promise((r) => setTimeout(r, 560)),
    )
    await capture("03-presentation-mode.png")
    await page.keyboard.press("Escape")
    await expect(page.getByTestId("presentation-overlay")).toBeHidden()

    // 04: Project Roadmap Database — Table View
    await openDocFromSidebar(page, "Project Roadmap & Tasks")
    const dbBlock = page.getByTestId("db-block").first()
    await expect(dbBlock.getByTestId("db-table-view")).toBeVisible()
    await dbBlock.scrollIntoViewIfNeeded()
    await capture("04-database-table.png")

    // 05: Database Kanban Sticky-Note View
    await dbBlock.getByTestId("db-view-tab-kanban").click()
    await expect(dbBlock.getByTestId("db-kanban-view")).toBeVisible()
    await dbBlock.scrollIntoViewIfNeeded()
    await capture("05-database-kanban.png")

    // 06: Database Calendar View
    await dbBlock.getByTestId("db-view-tab-calendar").click()
    await expect(dbBlock.getByTestId("db-calendar-view")).toBeVisible()
    await dbBlock.scrollIntoViewIfNeeded()
    await capture("06-database-calendar.png")

    // 07: All Docs / Collections View
    await page.getByTestId("nav-all-docs").click()
    await expect(page.getByTestId("view-all-docs")).toBeVisible()
    await capture("07-all-docs-collections.png")

    // 08: Journals Calendar View
    await page.getByTestId("nav-journals").click()
    await expect(page.getByTestId("view-journals")).toBeVisible()
    await expect(page.locator('[data-testid^="journal-day-"]').first()).toBeVisible()
    await capture("08-journals-calendar.png")

    // 09: Knowledge Graph View
    await page.getByTestId("nav-graph").click()
    await expect(page.getByTestId("view-graph")).toBeVisible()
    await expect(page.getByTestId("knowledge-graph-svg").locator("[data-graph-node]").first()).toBeVisible()
    await capture("09-knowledge-graph.png")

    // Return to Welcome Page for crisp theme contrast showcases (10, 11, 12)
    await openDocFromSidebar(page, "Welcome to Looseleaf AFFiNE")
    await expect(page.getByTestId("page-editor")).toBeVisible()

    const switchThemeAndCapture = async (
      themeBtnId: string,
      verifyTheme: () => Promise<void>,
      filename: string,
    ) => {
      await page.getByTestId("nav-settings").click()
      await expect(page.getByTestId("settings-modal")).toBeVisible()
      await page.getByTestId(themeBtnId).click()
      await verifyTheme()
      await page.keyboard.press("Escape")
      await expect(page.getByTestId("settings-modal")).toBeHidden()
      await capture(filename)
    }

    const html = page.locator("html")

    // 10: Dark Chalkboard Theme
    await switchThemeAndCapture(
      "theme-btn-dark",
      async () => {
        await expect(html).toHaveClass(/\bdark\b/)
      },
      "10-dark-chalkboard.png",
    )

    // 11: Forest Theme
    await switchThemeAndCapture(
      "theme-btn-forest",
      async () => {
        await expect(html).toHaveAttribute("data-theme", "forest")
      },
      "11-forest-theme.png",
    )

    // 12: Zine Theme
    await switchThemeAndCapture(
      "theme-btn-zine",
      async () => {
        await expect(html).toHaveAttribute("data-theme", "zine")
      },
      "12-zine-theme.png",
    )

    // Restore Light Desk before mobile captures
    await page.getByTestId("nav-settings").click()
    await page.getByTestId("theme-btn-light").click()
    await expect(html).not.toHaveAttribute("data-theme")
    await expect(html).not.toHaveClass(/\bdark\b/)
    await page.keyboard.press("Escape")
    await expect(page.getByTestId("settings-modal")).toBeHidden()
    await page.waitForLoadState("networkidle")

    await desktopCtx.close()

    // -------------------------------------------------------------------------
    // Part B: Mobile Android 412x915 Screenshots (13 and 14)
    // -------------------------------------------------------------------------
    const mobileCtx = await browser.newContext({
      viewport: { width: 412, height: 915 },
      hasTouch: true,
      isMobile: true,
      deviceScaleFactor: 2,
      userAgent:
        "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
    })
    const mobilePage = await mobileCtx.newPage()
    const mobileHealth = attachHealthGuards(mobilePage)

    const captureMobile = async (filename: string) => {
      await mobilePage.evaluate(async () => {
        if (document.fonts && document.fonts.ready) {
          await document.fonts.ready
        }
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
      })
      await mobileHealth.assertHealthy(filename)
      await mobilePage.screenshot({
        path: path.join(SCREENSHOT_DIR, filename),
        animations: "disabled",
      })
    }

    await waitForWorkspaceReady(mobilePage, server.baseUrl)

    // 13: Mobile 412x915 Page Mode
    await expect(mobilePage.getByTestId("mobile-top-bar")).toBeVisible()
    await expect(mobilePage.getByTestId("mobile-bottom-nav")).toBeVisible()
    await expect(mobilePage.getByTestId("page-editor")).toBeVisible()
    await captureMobile("13-mobile-android-page.png")

    // 14: Mobile 412x915 Edgeless Mode
    await mobilePage.getByTestId("mobile-menu-btn").click()
    const mobileSidebar = mobilePage.getByTestId("mobile-sidebar")
    await expect(mobileSidebar).toBeVisible()
    await mobileSidebar.locator("button", { hasText: "Architecture Whiteboard" }).first().click()
    await expect(mobilePage.getByTestId("edgeless-canvas")).toBeVisible()
    await mobilePage.getByTestId("btn-fit-screen").click()
    await mobilePage.evaluate(
      () => new Promise((r) => setTimeout(r, 450)),
    )
    await captureMobile("14-mobile-android-edgeless.png")

    await mobileCtx.close()

    // Verify all 14 files exist and are non-empty PNGs
    const expectedFiles = [
      "01-page-light.png",
      "02-edgeless-light.png",
      "03-presentation-mode.png",
      "04-database-table.png",
      "05-database-kanban.png",
      "06-database-calendar.png",
      "07-all-docs-collections.png",
      "08-journals-calendar.png",
      "09-knowledge-graph.png",
      "10-dark-chalkboard.png",
      "11-forest-theme.png",
      "12-zine-theme.png",
      "13-mobile-android-page.png",
      "14-mobile-android-edgeless.png",
    ]
    for (const file of expectedFiles) {
      const full = path.join(SCREENSHOT_DIR, file)
      expect(fs.existsSync(full), `Expected screenshot ${full} to exist`).toBe(true)
      const stat = fs.statSync(full)
      expect(stat.size, `Expected screenshot ${full} to be non-empty`).toBeGreaterThan(5_000)
    }
  })
})
