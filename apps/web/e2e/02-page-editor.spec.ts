import { expect, test } from "@playwright/test"
import {
  attachHealthGuards,
  dispatchImeComposition,
  openDocViaAllDocs,
  waitForRpcSettled,
  waitForWorkspaceReady,
} from "./helpers"

test.describe("02 - Page Editor, Slash Menu, Mentions, Find/Replace, Undo/Redo & IME", () => {
  test("creates rich page with slash blocks, markdown shortcuts, mentions/backlinks, block menu, find/replace, undo/redo, CJK IME & SQLite reload persistence", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // Helper: append and focus a fresh empty paragraph at bottom of document
    const appendAndFocusParagraph = async () => {
      await page.locator('[aria-label="Add new paragraph"]').click()
      const emptyInput = page.locator('[data-slot="rich-text-input"][data-empty="true"]').last()
      await expect(emptyInput).toBeVisible()
      const blockId = await emptyInput.getAttribute("data-block-id")
      const stableInput = blockId
        ? page.locator(`[data-slot="rich-text-input"][data-block-id="${blockId}"]`)
        : emptyInput
      await stableInput.click()
      return stableInput
    }

    // 1. Create a new Page document & edit title
    await page.getByTestId("btn-new-doc").click()
    await expect(page.getByTestId("page-editor")).toBeVisible()

    const docTitle = "QA Editor Verification Page"
    const titleInput = page.getByTestId("doc-title-input")
    await titleInput.fill(docTitle)
    await titleInput.press("Enter")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText(docTitle)
    await expect(page.locator('[data-slot="rich-text-input"]').first()).toBeVisible()

    // 2. Slash Menu (/): Heading, Todo, Callout, Code+Mermaid, LaTeX, Simple Table, Divider
    const runSlashCommand = async (slashQuery: string, itemId: string) => {
      const input = await appendAndFocusParagraph()
      await page.keyboard.type(`/${slashQuery}`)
      const menu = page.getByTestId("slash-menu")
      await expect(menu).toBeVisible()
      const option = menu.getByTestId(`slash-item-${itemId}`)
      await expect(option).toBeVisible()
      await option.click()
      await expect(menu).toBeHidden()
    }

    // Heading 2
    await runSlashCommand("h2", "h2")
    await page.keyboard.type("Section Overview")
    await expect(page.locator('[data-block-kind="heading"]', { hasText: "Section Overview" })).toBeVisible()

    // Todo + check checkbox
    await runSlashCommand("todo", "todo")
    await page.keyboard.type("Verify SQLite persistence")
    const todoBlock = page.locator('[data-block-kind="todoList"]', {
      hasText: "Verify SQLite persistence",
    })
    await expect(todoBlock).toBeVisible()
    const todoCheckbox = todoBlock.locator('[data-testid^="todo-checkbox-"]')
    await todoCheckbox.click()
    await expect(todoCheckbox).toHaveAttribute("data-state", "checked")

    // Callout
    await runSlashCommand("callout", "callout")
    await page.keyboard.type("Important local-first offline guarantee")
    await expect(
      page.locator('[data-block-kind="callout"]', {
        hasText: "Important local-first offline guarantee",
      }),
    ).toBeVisible()

    // Code + Mermaid live diagram
    await runSlashCommand("mermaid", "mermaid")
    const mermaidBlock = page.locator('[data-testid^="code-block-"]').first()
    await expect(mermaidBlock).toBeVisible()
    const mermaidPreview = mermaidBlock.locator('[data-testid^="code-live-preview-"]')
    await expect(mermaidPreview).toBeVisible()
    await expect(mermaidPreview.locator("svg")).toBeVisible({ timeout: 15_000 })

    // LaTeX display math (KaTeX)
    await runSlashCommand("latex", "latex")
    const latexBlock = page.locator('[data-testid^="latex-block-"]').first()
    await expect(latexBlock).toBeVisible()
    await expect(latexBlock.locator(".katex")).toBeVisible()

    // Simple Table
    await runSlashCommand("simple", "simple-table")
    const simpleTable = page.locator('[data-testid^="simple-table-"]').first()
    await expect(simpleTable).toBeVisible()
    await expect(simpleTable.locator("input").first()).toHaveValue("Column 1")

    // Divider
    await runSlashCommand("divider", "divider")
    await expect(page.locator('[data-testid^="divider-block-"]').first()).toBeVisible()

    await health.assertHealthy("slash-blocks")

    // 3. Markdown shortcuts (block prefix + inline bold/code)
    await appendAndFocusParagraph()
    await page.keyboard.type("### Markdown Shortcut Heading")
    await expect(
      page.locator('[data-block-kind="heading"]', { hasText: "Markdown Shortcut Heading" }),
    ).toBeVisible()

    await appendAndFocusParagraph()
    await page.keyboard.type("- Bullet with **bold** and `code`")
    const bulletBlock = page.locator('[data-block-kind="bulletedList"]', { hasText: "Bullet with" })
    await expect(bulletBlock).toBeVisible()
    await expect(bulletBlock.locator("span.font-bold", { hasText: "bold" })).toBeVisible()
    await expect(bulletBlock.locator("span.font-mono", { hasText: "code" })).toBeVisible()

    // 4. @ and [[ linked doc mentions + Backlinks panel verification
    await appendAndFocusParagraph()
    await page.keyboard.type("Ref via @Welcome")
    const mentionMenu = page.getByTestId("mention-menu")
    await expect(mentionMenu).toBeVisible()
    await mentionMenu.getByRole("option", { name: /Welcome to Looseleaf AFFiNE/ }).click()
    await expect(mentionMenu).toBeHidden()

    await page.keyboard.type("and wiki [[Architecture")
    await expect(mentionMenu).toBeVisible()
    await mentionMenu.getByRole("option", { name: /Architecture Whiteboard/ }).click()
    await expect(mentionMenu).toBeHidden()

    const welcomeChip = page.locator('[data-doc-ref]', { hasText: "Welcome to Looseleaf AFFiNE" }).first()
    await expect(welcomeChip).toBeVisible()
    await expect(page.locator('[data-doc-ref]', { hasText: "Architecture Whiteboard" }).first()).toBeVisible()

    // Wait for link save RPC, then click chip to navigate to Welcome and verify Backlinks panel
    await waitForRpcSettled(page)
    await welcomeChip.click()
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Welcome to Looseleaf AFFiNE")
    const backlinksSection = page.getByTestId("backlinks-section")
    await backlinksSection.scrollIntoViewIfNeeded()
    await expect(backlinksSection).toContainText(docTitle)

    // Jump back to our QA page from Backlinks!
    await backlinksSection.getByRole("button", { name: docTitle }).first().click()
    await expect(page.getByTestId("topbar-doc-title")).toHaveText(docTitle)
    await health.assertHealthy("mentions-backlinks")

    // 5. Block action menu: Turn Into -> Quote, Duplicate, Delete
    await appendAndFocusParagraph()
    await page.keyboard.type("Action Menu Target")
    const actionBlock = page.locator('[data-testid^="block-item-"]', {
      hasText: "Action Menu Target",
    })
    await expect(actionBlock).toHaveCount(1)

    // Turn Into -> Quote
    await actionBlock.first().getByTestId("block-drag-handle").click()
    await page.getByRole("menuitem", { name: "Turn Into" }).hover()
    await page.getByRole("menuitem", { name: "Quote" }).click()
    await expect(actionBlock.first()).toHaveAttribute("data-block-kind", "quote")

    // Duplicate
    await actionBlock.first().getByTestId("block-drag-handle").click()
    await page.getByRole("menuitem", { name: "Duplicate" }).click()
    await expect(actionBlock).toHaveCount(2)

    // Delete duplicate
    await actionBlock.nth(1).getByTestId("block-drag-handle").click()
    await page.getByRole("menuitem", { name: "Delete Block" }).click()
    await expect(actionBlock).toHaveCount(1)

    // 6. Find & Replace (Cmd/Ctrl+F) + Undo / Redo
    await appendAndFocusParagraph()
    await page.keyboard.type("Replaceable alpha token and alpha second")
    const replaceTarget = page.locator('[data-testid^="block-item-"]', {
      hasText: "Replaceable alpha token",
    })
    await expect(replaceTarget).toBeVisible()
    // Blur first to make sure pre-replace state is committed to undo stack
    await titleInput.click()
    await waitForRpcSettled(page)

    await page.keyboard.press("ControlOrMeta+f")
    const findBar = page.getByTestId("find-replace-bar")
    await expect(findBar).toBeVisible()
    await page.getByTestId("find-input").fill("alpha")
    await expect(page.getByTestId("find-match-count")).toHaveText("1 / 2")

    await findBar.locator('button[aria-label="Toggle replace"]').click()
    await page.getByTestId("replace-input").fill("omega")
    await findBar.getByRole("button", { name: "All", exact: true }).click()
    await expect(
      page.locator('[data-testid^="block-item-"]', {
        hasText: "Replaceable omega token and omega second",
      }),
    ).toBeVisible()
    await findBar.locator('button[aria-label="Close find bar"]').click()
    await expect(findBar).toBeHidden()

    // Undo restores "alpha", Redo restores "omega"
    await waitForRpcSettled(page)
    await expect(page.getByTestId("btn-undo")).toBeEnabled()
    await page.getByTestId("btn-undo").click()
    await expect(
      page.locator('[data-testid^="block-item-"]', {
        hasText: "Replaceable alpha token and alpha second",
      }),
    ).toBeVisible()

    await expect(page.getByTestId("btn-redo")).toBeEnabled()
    await page.getByTestId("btn-redo").click()
    await expect(
      page.locator('[data-testid^="block-item-"]', {
        hasText: "Replaceable omega token and omega second",
      }),
    ).toBeVisible()

    // 7. Dedicated Android / CJK IME composition safety test
    const imeInput = await appendAndFocusParagraph()
    await dispatchImeComposition(imeInput, ["n", "ni", "nihao", "你好", "你好世界"], {
      sendKey229DuringComposition: true,
    })
    await dispatchImeComposition(imeInput, [" — ", " — nihon", " — 日本語テスト"], {
      sendKey229DuringComposition: true,
    })
    await expect(imeInput).toHaveText("你好世界 — 日本語テスト")

    // Also test a follow-up plain composition on the same block to ensure zero character drops
    await dispatchImeComposition(imeInput, [" 안", " 안녕"], {
      sendKey229DuringComposition: true,
    })
    await expect(imeInput).toHaveText("你好世界 — 日本語テスト 안녕")

    // Blur so debounced save flushes immediately, then wait for all RPC writes to finish
    await imeInput.blur()
    await waitForRpcSettled(page)
    await health.assertHealthy("pre-reload")

    // 8. Full page.reload() SQLite persistence verification
    await page.reload({ waitUntil: "domcontentloaded" })
    await expect(page.getByTestId("workbench-shell")).toBeVisible()
    await openDocViaAllDocs(page, docTitle)
    await expect(page.getByTestId("topbar-doc-title")).toHaveText(docTitle)

    await expect(page.locator('[data-block-kind="heading"]', { hasText: "Section Overview" })).toBeVisible()
    const reloadedTodo = page.locator('[data-block-kind="todoList"]', {
      hasText: "Verify SQLite persistence",
    })
    await expect(reloadedTodo).toBeVisible()
    await expect(reloadedTodo.locator('[data-testid^="todo-checkbox-"]')).toHaveAttribute(
      "data-state",
      "checked",
    )
    await expect(
      page.locator('[data-block-kind="callout"]', {
        hasText: "Important local-first offline guarantee",
      }),
    ).toBeVisible()
    await expect(page.locator('[data-testid^="code-block-"]').first()).toBeVisible()
    await expect(page.locator('[data-testid^="latex-block-"] .katex').first()).toBeVisible()
    await expect(page.locator('[data-testid^="simple-table-"]').first()).toBeVisible()
    await expect(page.locator('[data-testid^="divider-block-"]').first()).toBeVisible()
    await expect(
      page.locator('[data-block-kind="quote"]', { hasText: "Action Menu Target" }),
    ).toBeVisible()
    await expect(
      page.locator('[data-testid^="block-item-"]', {
        hasText: "Replaceable omega token and omega second",
      }),
    ).toBeVisible()
    await expect(
      page.locator('[data-slot="rich-text-input"]', { hasText: "你好世界 — 日本語テスト 안녕" }),
    ).toBeVisible()

    await health.assertHealthy("post-reload")
  })
})
