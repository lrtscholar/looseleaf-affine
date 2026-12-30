import { expect, test } from "@playwright/test"
import {
  attachHealthGuards,
  openDocFromSidebar,
  waitForRpcSettled,
  waitForWorkspaceReady,
} from "./helpers"

test.describe("08 - Phase 2 Local AI Copilot, Hybrid RAG, Undoable Agent & MCP Settings", () => {
  test("verifies grounded RAG with clickable citations, undoable agent receipt, destructive confirmation gate, persisted feedback loop & AI/MCP settings", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // Ensure a seeded document is active so doc-scoped agent actions & margin review work
    await openDocFromSidebar(page, "Welcome to Looseleaf AFFiNE")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Welcome to Looseleaf AFFiNE")

    // 1. Open AI Copilot drawer via top workbench button (and verify Cmd/Ctrl+J toggle works)
    const aiBtn = page.getByTestId("btn-ai-copilot")
    await expect(aiBtn).toBeVisible()
    await aiBtn.click()
    const drawer = page.getByTestId("ai-copilot-drawer")
    await expect(drawer).toBeVisible()
    await health.assertHealthy("ai-copilot-open")

    // Quick verify Cmd/Ctrl+J closes and reopens drawer
    await page.keyboard.press("ControlOrMeta+j")
    await expect(drawer).toBeHidden()
    await page.keyboard.press("ControlOrMeta+j")
    await expect(drawer).toBeVisible()

    // 2. Grounded Hybrid RAG Query -> Citation chip opens Center Peek modal
    await page.getByTestId("ai-tab-ask").click()
    const ragInput = page.getByTestId("ai-rag-input")
    await expect(ragInput).toBeVisible()
    await ragInput.fill("Looseleaf")
    await page.getByTestId("ai-rag-submit").click()

    const ragAnswer = page.getByTestId("ai-rag-answer")
    await expect(ragAnswer).toBeVisible({ timeout: 15_000 })
    await expect(ragAnswer).toContainText(/looseleaf/i)

    // Expand Hybrid Sources (FTS5 + Vector + Graph) breakdown
    await page.getByTestId("ai-hybrid-sources-toggle").click()
    await expect(ragAnswer).toContainText(/rrf:/i)

    // Click citation [1] chip to open cited document in Center Peek modal
    const citation1 = page.getByTestId("ai-citation-1")
    await expect(citation1).toBeVisible()
    await citation1.click()
    const peekModal = page.getByTestId("center-peek-modal")
    await expect(peekModal).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(peekModal).toBeHidden()

    // 3. Submit Thumbs Up feedback on the RAG answer
    await page.getByTestId("ai-feedback-up").click()
    await expect(ragAnswer).toContainText("Saved locally")
    await waitForRpcSettled(page)
    await health.assertHealthy("ai-rag-and-feedback")

    // 4. Actions Tab: Undoable Agent Action (Auto-Tag & Link + Margin Review Receipt & Undo)
    await page.getByTestId("ai-tab-actions").click()
    await page.getByTestId("ai-quick-marginReview").click()
    const receipt = page.getByTestId("ai-receipt-card")
    await expect(receipt).toBeVisible({ timeout: 15_000 })
    await expect(receipt).toContainText(/AI Execution Receipt/i)

    // Undo AI Batch if undoDocIds were returned by the backend
    const undoBtn = page.getByTestId("ai-undo-btn")
    if (await undoBtn.isVisible().catch(() => false)) {
      await undoBtn.click()
      await expect(undoBtn).toBeDisabled()
      await expect(undoBtn).toContainText(/Batch Undone/i)
    }

    // Run NL -> Collection quick action and verify receipt renders cleanly
    await page.getByTestId("ai-quick-nlToCollection").click()
    await expect(receipt).toBeVisible({ timeout: 15_000 })
    await health.assertHealthy("ai-agent-actions")

    // 5. Confirmation Dialog gating on destructive prompt + Cancel
    const agentInput = page.getByTestId("ai-agent-input")
    await agentInput.fill("delete all docs in trash")
    await page.getByTestId("ai-agent-submit").click()
    const confirmDialog = page.getByTestId("ai-confirm-dialog")
    await expect(confirmDialog).toBeVisible({ timeout: 10_000 })
    await expect(page.getByTestId("ai-confirm-btn")).toBeVisible()
    await page.getByTestId("ai-confirm-cancel").click()
    await expect(confirmDialog).toBeHidden()
    await health.assertHealthy("ai-confirm-gate")

    // 6. Reload & verify feedback memory persists in Settings -> AI & MCP
    await waitForRpcSettled(page)
    await page.reload({ waitUntil: "domcontentloaded" })
    await expect(page.getByTestId("workbench-shell")).toBeVisible({ timeout: 20_000 })

    await page.getByTestId("nav-settings").click()
    const settingsModal = page.getByTestId("settings-modal")
    await expect(settingsModal).toBeVisible()
    await page.getByTestId("settings-tab-ai").click()

    const aiSettingsPanel = page.getByTestId("ai-settings-panel")
    await expect(aiSettingsPanel).toBeVisible({ timeout: 15_000 })

    // Verify Hardware Profile card
    const hwCard = page.getByTestId("ai-hardware-profile")
    await expect(hwCard).toBeVisible()
    await expect(hwCard).toContainText(/cores/i)

    // Verify persisted Thumbs Up feedback survived reload
    await expect(aiSettingsPanel).toContainText("Looseleaf")

    // Trigger Scan Local Servers & Reindex Workspace
    await page.getByTestId("ai-scan-providers").click()
    await waitForRpcSettled(page)
    await page.getByTestId("ai-reindex-btn").click()
    await expect(aiSettingsPanel).toContainText(/Last reindex:/i, { timeout: 15_000 })

    // Verify copyable MCP JSON config renders
    const mcpConfig = page.getByTestId("ai-mcp-config")
    await expect(mcpConfig).toBeVisible()
    await expect(mcpConfig).toContainText("mcpServers")
    await expect(mcpConfig).toContainText("la-mcp")

    await health.assertHealthy("ai-settings-and-mcp")
  })
})
