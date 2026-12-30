import fs from "node:fs"
import { expect, test } from "@playwright/test"
import {
  attachHealthGuards,
  openDocFromSidebar,
  waitForRpcSettled,
  waitForWorkspaceReady,
} from "./helpers"

test.describe("05 - FTS5 Quick Search, Import/Export & Looseleaf Themes/Settings", () => {
  test("verifies Cmd/Ctrl+K FTS5 search with <mark> snippets, Markdown round-trip & JSON export, all 4 themes, paper stocks, density & shortcuts", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // 1. Quick Search (Cmd/Ctrl+K) via Rust FTS5 with <mark> snippet + navigation
    await page.keyboard.press("ControlOrMeta+k")
    const palette = page.getByTestId("command-palette")
    await expect(palette).toBeVisible()
    const paletteInput = page.getByTestId("command-palette-input")
    await expect(paletteInput).toBeFocused()

    await paletteInput.fill("SQLite")
    // Wait for FTS5 search results containing <mark> highlight snippet
    const markHighlight = palette.locator("mark").first()
    await expect(markHighlight).toBeVisible()
    await expect(markHighlight).toContainText(/sqlite/i)

    // Navigate to a matching hit via click
    const archHit = palette.getByRole("option", { name: /Architecture Whiteboard/ }).first()
    if (await archHit.isVisible().catch(() => false)) {
      await archHit.click()
      await expect(palette).toBeHidden()
      await expect(page.getByTestId("topbar-doc-title")).toHaveText("Architecture Whiteboard")
    } else {
      await palette.getByRole("option").first().click()
      await expect(palette).toBeHidden()
    }
    await health.assertHealthy("fts5-search")

    // 2. Markdown export & import round-trip + JSON snapshot export
    await openDocFromSidebar(page, "Welcome to Looseleaf AFFiNE")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Welcome to Looseleaf AFFiNE")

    await page.getByTestId("nav-import-export").click()
    const ioDialog = page.getByTestId("import-export-dialog")
    await expect(ioDialog).toBeVisible()

    // Switch to Export tab
    await page.getByTestId("tab-export").click()

    // Export Markdown (.md)
    const mdDownloadPromise = page.waitForEvent("download")
    await page.getByTestId("export-btn-markdown").click()
    const mdDownload = await mdDownloadPromise
    expect(mdDownload.suggestedFilename()).toMatch(/\.md$/i)
    const mdPath = await mdDownload.path()
    expect(mdPath).toBeTruthy()
    const exportedMd = fs.readFileSync(mdPath!, "utf-8")
    expect(exportedMd).toContain("Welcome to Looseleaf AFFiNE")
    expect(exportedMd.length).toBeGreaterThan(50)

    // Export JSON snapshot (.json)
    const jsonDownloadPromise = page.waitForEvent("download")
    await page.getByTestId("export-btn-json").click()
    const jsonDownload = await jsonDownloadPromise
    expect(jsonDownload.suggestedFilename()).toMatch(/\.json$/i)
    const jsonPath = await jsonDownload.path()
    expect(jsonPath).toBeTruthy()
    const exportedJsonText = fs.readFileSync(jsonPath!, "utf-8")
    const parsedSnapshot = JSON.parse(exportedJsonText) as Record<string, unknown>
    expect(parsedSnapshot).toBeTruthy()
    expect(exportedJsonText).toContain("Welcome to Looseleaf AFFiNE")

    // Switch to Import tab and round-trip the exported Markdown with a unique QA title
    await page.getByTestId("tab-import").click()
    const roundTripTitle = "Round-Trip Imported QA Markdown"
    const roundTripMd = `# ${roundTripTitle}\n\n${exportedMd.replace(/^#\s+.*\n?/, "")}\n\n- Round-trip verification marker`
    await page.getByTestId("import-paste-textarea").fill(roundTripMd)
    await page.getByTestId("btn-confirm-import").click()

    await expect(ioDialog).toBeHidden()
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await expect(page.getByTestId("doc-title-input")).toHaveValue(roundTripTitle)
    await expect(page.getByTestId("page-editor")).toContainText("Round-trip verification marker")
    await health.assertHealthy("import-export")

    // 3. Settings modal: ALL 4 Looseleaf themes, Paper Stock, Density, and Keyboard Shortcuts tab
    await page.getByTestId("nav-settings").click()
    const settingsModal = page.getByTestId("settings-modal")
    await expect(settingsModal).toBeVisible()

    const html = page.locator("html")

    // Theme 1 -> Dark Chalkboard
    await page.getByTestId("theme-btn-dark").click()
    await expect(html).toHaveClass(/\bdark\b/)
    await expect(html).not.toHaveAttribute("data-theme")
    await health.assertHealthy("theme-dark")

    // Theme 2 -> Forest
    await page.getByTestId("theme-btn-forest").click()
    await expect(html).not.toHaveClass(/\bdark\b/)
    await expect(html).toHaveAttribute("data-theme", "forest")
    await health.assertHealthy("theme-forest")

    // Theme 3 -> Zine
    await page.getByTestId("theme-btn-zine").click()
    await expect(html).not.toHaveClass(/\bdark\b/)
    await expect(html).toHaveAttribute("data-theme", "zine")
    await health.assertHealthy("theme-zine")

    // Theme 4 -> Light Desk (restore default)
    await page.getByTestId("theme-btn-light").click()
    await expect(html).not.toHaveClass(/\bdark\b/)
    await expect(html).not.toHaveAttribute("data-theme")
    await health.assertHealthy("theme-light")

    // Paper Stock switcher
    await page.getByTestId("paper-stock-graph").click()
    await expect(page.getByTestId("paper-stock-graph")).toHaveClass(/border-marker/)
    await page.getByTestId("paper-stock-dot-grid").click()
    await expect(page.getByTestId("paper-stock-dot-grid")).toHaveClass(/border-marker/)
    await page.getByTestId("paper-stock-paper").click()
    await expect(page.getByTestId("paper-stock-paper")).toHaveClass(/border-marker/)

    // Density switcher (comfortable / compact / calm)
    await page.getByTestId("density-btn-compact").click()
    await expect(html).toHaveAttribute("data-density", "compact")
    await page.getByTestId("density-btn-calm").click()
    await expect(html).toHaveAttribute("data-density", "calm")
    await page.getByTestId("density-btn-comfortable").click()
    await expect(html).toHaveAttribute("data-density", "comfortable")

    // Keyboard Shortcuts tab
    await page.getByTestId("settings-tab-shortcuts").click()
    const shortcutsSheet = page.getByTestId("shortcuts-cheat-sheet")
    await expect(shortcutsSheet).toBeVisible()
    await expect(shortcutsSheet).toContainText("Quick Search & Command Palette")
    await expect(shortcutsSheet).toContainText("Toggle Page ⇄ Edgeless Mode")
    await expect(shortcutsSheet).toContainText("Edgeless Whiteboard Tools")

    // Close Settings modal
    await page.keyboard.press("Escape")
    await expect(settingsModal).toBeHidden()
    await waitForRpcSettled(page)
    await health.assertHealthy("final")
  })
})
