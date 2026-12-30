import fs from "node:fs"
import { expect, test } from "@playwright/test"
import {
  attachHealthGuards,
  openDocFromSidebar,
  waitForRpcSettled,
  waitForWorkspaceReady,
} from "./helpers"

test.describe("04 - Edgeless Infinite Whiteboard, Mindmap, Presentation & SVG Export", () => {
  test("verifies mode switch, seeded elements, shapes, sticky, note card, smart connector reroute, mindmap expansion & layout, brush+eraser, presentation+laser, and SVG export", async ({
    page,
  }) => {
    const health = attachHealthGuards(page)
    await waitForWorkspaceReady(page)

    // 1. Open "Architecture Whiteboard"
    await openDocFromSidebar(page, "Architecture Whiteboard")
    await expect(page.getByTestId("topbar-doc-title")).toHaveText("Architecture Whiteboard")
    const canvas = page.getByTestId("edgeless-canvas")
    await expect(canvas).toBeVisible()

    // 2. Test Page <-> Edgeless toggle pill AND Alt+S keyboard shortcut
    await page.getByTestId("mode-switch-page").click()
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await expect(page.getByTestId("mode-switch-page")).toHaveAttribute("aria-pressed", "true")

    await page.keyboard.press("Alt+s")
    await expect(canvas).toBeVisible()
    await expect(page.getByTestId("mode-switch-edgeless")).toHaveAttribute("aria-pressed", "true")

    await page.keyboard.press("Alt+s")
    await expect(page.getByTestId("page-editor")).toBeVisible()
    await page.getByTestId("mode-switch-edgeless").click()
    await expect(canvas).toBeVisible()

    // 3. Verify seeded Mindmap, Shapes, Sticky Notes, Connectors, Frames & Note Card render
    await expect(canvas.getByTestId("edgeless-el-mindmap")).toHaveCount(1)
    expect(await canvas.getByTestId("edgeless-el-shape").count()).toBeGreaterThanOrEqual(3)
    expect(await canvas.getByTestId("edgeless-el-stickyNote").count()).toBeGreaterThanOrEqual(3)
    expect(await canvas.getByTestId("edgeless-el-connector").count()).toBeGreaterThanOrEqual(2)
    expect(await canvas.getByTestId("edgeless-el-frame").count()).toBeGreaterThanOrEqual(2)
    expect(await canvas.getByTestId("edgeless-el-noteCard").count()).toBeGreaterThanOrEqual(1)

    // Fit all content cleanly into view so we have open canvas area below the 16:9 frames
    await page.getByTestId("btn-fit-screen").click()
    const stageBox = (await canvas.boundingBox())!
    expect(stageBox).not.toBeNull()

    // Helper: empty canvas band below the slides and well above the floating bottom toolbar
    const openY = stageBox.y + stageBox.height - 210
    const openX1 = stageBox.x + 120

    // 4. Draw two new Scribbled Shapes (Shape A & Shape B) so we can connect & reroute them cleanly
    const initialShapeCount = await canvas.getByTestId("edgeless-el-shape").count()
    const beforeShapeIds = new Set(
      await canvas
        .getByTestId("edgeless-el-shape")
        .evaluateAll((els) => els.map((e) => e.getAttribute("data-element-id") || "")),
    )

    // Press 's' for Shape tool (no popover blocking canvas)
    await page.keyboard.press("s")
    await expect(page.getByTestId("tool-shape")).toHaveAttribute("aria-pressed", "true")
    await page.mouse.move(openX1, openY)
    await page.mouse.down()
    await page.mouse.move(openX1 + 120, openY + 70, { steps: 6 })
    await page.mouse.up()
    await expect(canvas.getByTestId("edgeless-el-shape")).toHaveCount(initialShapeCount + 1)

    const shapeAId = await canvas
      .getByTestId("edgeless-el-shape")
      .evaluateAll((els, prev) => {
        const set = new Set(prev)
        return (
          els
            .map((e) => e.getAttribute("data-element-id") || "")
            .find((id) => id && !set.has(id)) ?? ""
        )
      }, Array.from(beforeShapeIds))
    expect(shapeAId).toBeTruthy()
    beforeShapeIds.add(shapeAId)

    await page.keyboard.press("s")
    await page.mouse.move(openX1 + 230, openY)
    await page.mouse.down()
    await page.mouse.move(openX1 + 350, openY + 70, { steps: 6 })
    await page.mouse.up()
    await expect(canvas.getByTestId("edgeless-el-shape")).toHaveCount(initialShapeCount + 2)

    const shapeBId = await canvas
      .getByTestId("edgeless-el-shape")
      .evaluateAll((els, prev) => {
        const set = new Set(prev)
        return (
          els
            .map((e) => e.getAttribute("data-element-id") || "")
            .find((id) => id && !set.has(id)) ?? ""
        )
      }, Array.from(beforeShapeIds))
    expect(shapeBId).toBeTruthy()

    // 5. Add a Sticky Note (picking Blue from color popover closes popover automatically)
    const beforeStickyIds = await canvas
      .getByTestId("edgeless-el-stickyNote")
      .evaluateAll((els) => els.map((e) => e.getAttribute("data-element-id") || ""))
    const initialStickyCount = beforeStickyIds.length

    await page.getByTestId("tool-sticky").click()
    await page.getByTestId("sticky-color-blue").click()
    await expect(page.getByTestId("tool-sticky")).toHaveAttribute("aria-pressed", "true")
    await page.mouse.click(openX1 + 490, openY + 30)
    await expect(canvas.getByTestId("edgeless-el-stickyNote")).toHaveCount(initialStickyCount + 1)

    const newStickyId = await canvas
      .getByTestId("edgeless-el-stickyNote")
      .evaluateAll((els, prev) => {
        const set = new Set(prev)
        return (
          els
            .map((e) => e.getAttribute("data-element-id") || "")
            .find((id) => id && !set.has(id)) ?? ""
        )
      }, beforeStickyIds)
    expect(newStickyId).toBeTruthy()
    const newStickyLoc = canvas.locator(`[data-element-id="${newStickyId}"]`)

    const stickyTextarea = page.getByTestId("inline-sticky-textarea")
    if (!(await stickyTextarea.isVisible().catch(() => false))) {
      await newStickyLoc.dblclick()
    }
    await expect(stickyTextarea).toBeVisible()
    await stickyTextarea.fill("QA Whiteboard Sticky")
    await stickyTextarea.press("ControlOrMeta+Enter")
    await expect(newStickyLoc).toContainText("QA Whiteboard Sticky")

    // 6. Add a Note Card
    const initialNoteCount = await canvas.getByTestId("edgeless-el-noteCard").count()
    await page.getByTestId("tool-note").click()
    await expect(page.getByTestId("tool-note")).toHaveAttribute("aria-pressed", "true")
    await page.mouse.click(openX1 + 680, openY + 25)
    await expect(canvas.getByTestId("edgeless-el-noteCard")).toHaveCount(initialNoteCount + 1)
    await waitForRpcSettled(page)

    // 7. Connect Shape A -> Shape B with Smart Connector, then drag Shape A & verify reroute
    const shapeALoc = canvas.locator(`[data-element-id="${shapeAId}"]`)
    const shapeBLoc = canvas.locator(`[data-element-id="${shapeBId}"]`)
    const boxA = (await shapeALoc.boundingBox())!
    const boxB = (await shapeBLoc.boundingBox())!
    expect(boxA).not.toBeNull()
    expect(boxB).not.toBeNull()

    const beforeConnIds = await canvas
      .getByTestId("edgeless-el-connector")
      .evaluateAll((els) => els.map((e) => e.getAttribute("data-element-id") || ""))
    const initialConnCount = beforeConnIds.length

    await page.keyboard.press("c")
    await expect(page.getByTestId("tool-connector")).toHaveAttribute("aria-pressed", "true")
    await page.mouse.move(boxA.x + boxA.width - 2, boxA.y + boxA.height / 2)
    await page.mouse.down()
    await page.mouse.move(boxB.x + 2, boxB.y + boxB.height / 2, { steps: 10 })
    await page.mouse.up()
    await expect(canvas.getByTestId("edgeless-el-connector")).toHaveCount(initialConnCount + 1)
    await waitForRpcSettled(page)

    const newConnId = await canvas
      .getByTestId("edgeless-el-connector")
      .evaluateAll((els, prev) => {
        const set = new Set(prev)
        return (
          els
            .map((e) => e.getAttribute("data-element-id") || "")
            .find((id) => id && !set.has(id)) ?? ""
        )
      }, beforeConnIds)
    expect(newConnId).toBeTruthy()

    const newConnLoc = canvas.locator(`[data-element-id="${newConnId}"]`)
    const pathBeforeDrag = await newConnLoc.locator("path").first().getAttribute("d")
    expect(pathBeforeDrag).toBeTruthy()

    // Drag Shape A downward/left and confirm connector SVG path updates (reroutes)
    await page.keyboard.press("v")
    const freshBoxA = (await shapeALoc.boundingBox())!
    await page.mouse.move(freshBoxA.x + freshBoxA.width / 2, freshBoxA.y + freshBoxA.height / 2)
    await page.mouse.down()
    await page.mouse.move(
      freshBoxA.x + freshBoxA.width / 2 - 25,
      freshBoxA.y + freshBoxA.height / 2 + 55,
      { steps: 8 },
    )
    await page.mouse.up()
    await waitForRpcSettled(page)

    const pathAfterDrag = await newConnLoc.locator("path").first().getAttribute("d")
    expect(pathAfterDrag).toBeTruthy()
    expect(pathAfterDrag).not.toEqual(pathBeforeDrag)
    await health.assertHealthy("connector-reroute")

    // 8. Expand Mindmap (Tab child / Enter sibling) & switch layout
    const mindmapEl = canvas.getByTestId("edgeless-el-mindmap").first()
    const mmNodes = mindmapEl.locator('[data-testid^="mindmap-node-"]')
    const initialMmCount = await mmNodes.count()
    expect(initialMmCount).toBeGreaterThanOrEqual(4)

    // Select a child node ("Core Data")
    const coreDataNode = mindmapEl.locator('[data-testid="mindmap-node-child"]', {
      hasText: "Core Data",
    })
    await coreDataNode.click()
    await expect(page.getByTestId("edgeless-selection-toolbar")).toBeVisible()

    // Press Tab to add a child node
    await page.keyboard.press("Tab")
    const mmInput = page.getByTestId("mindmap-node-input")
    await expect(mmInput).toBeVisible()
    await mmInput.fill("QA Child Branch")
    await mmInput.press("Enter")
    await expect(mmInput).toBeHidden()
    await expect(mmNodes).toHaveCount(initialMmCount + 1)
    await expect(mindmapEl).toContainText("QA Child Branch")

    // Press Enter (while selected, not editing) to add a sibling node
    await page.keyboard.press("Enter")
    await expect(mmInput).toBeVisible()
    await mmInput.fill("QA Sibling Branch")
    await mmInput.press("Enter")
    await expect(mmInput).toBeHidden()
    await expect(mmNodes).toHaveCount(initialMmCount + 2)
    await expect(mindmapEl).toContainText("QA Sibling Branch")

    // Switch Mindmap layout to "right"
    const rightLayoutBtn = page
      .getByTestId("edgeless-selection-toolbar")
      .getByRole("button", { name: "right", exact: true })
    await rightLayoutBtn.click()
    await expect(rightLayoutBtn).toHaveClass(/bg-marker/)
    await health.assertHealthy("mindmap")

    // 9. Draw with Brush & erase with Eraser
    const initialBrushCount = await canvas.getByTestId("edgeless-el-brush").count()
    const brushX1 = stageBox.x + stageBox.width - 260
    const brushX2 = stageBox.x + stageBox.width - 120
    const brushY = stageBox.y + 95

    await page.keyboard.press("p")
    await expect(page.getByTestId("tool-brush")).toHaveAttribute("aria-pressed", "true")
    await page.mouse.move(brushX1, brushY)
    await page.mouse.down()
    await page.mouse.move(brushX2, brushY + 8, { steps: 10 })
    await page.mouse.up()
    await expect(canvas.getByTestId("edgeless-el-brush")).toHaveCount(initialBrushCount + 1)
    await waitForRpcSettled(page)

    // Erase the newly drawn brush stroke with Vector Eraser
    await page.keyboard.press("e")
    await expect(page.getByTestId("tool-eraser")).toHaveAttribute("aria-pressed", "true")
    await page.mouse.move(brushX1 - 12, brushY)
    await page.mouse.down()
    await page.mouse.move(brushX2 + 12, brushY + 8, { steps: 12 })
    await page.mouse.up()
    await expect(canvas.getByTestId("edgeless-el-brush")).toHaveCount(initialBrushCount)
    await page.keyboard.press("v")
    await health.assertHealthy("brush-eraser")

    // 10. Presentation Slide Mode across slides + Laser Pointer + Exit with Escape
    await page.getByTestId("btn-presentation").click()
    const presOverlay = page.getByTestId("presentation-overlay")
    await expect(presOverlay).toBeVisible()
    await expect(presOverlay).toContainText("1 / 2")
    await expect(presOverlay).toContainText("Slide 1: Core Architecture")

    // Verify Laser Pointer canvas & toggle active
    await expect(page.getByTestId("presentation-laser-canvas")).toBeVisible()
    const laserToggle = page.getByTestId("presentation-laser-toggle")
    await expect(laserToggle).toHaveAttribute("aria-pressed", "true")
    await laserToggle.click()
    await expect(laserToggle).toHaveAttribute("aria-pressed", "false")
    await page.keyboard.press("l")
    await expect(laserToggle).toHaveAttribute("aria-pressed", "true")

    // Sweep pointer across presentation slide to paint crimson laser trail
    await page.mouse.move(400, 320)
    await page.mouse.down()
    await page.mouse.move(620, 380, { steps: 8 })
    await page.mouse.up()

    // Advance to Slide 2
    await page.getByTestId("presentation-next").click()
    await expect(presOverlay).toContainText("2 / 2")
    await expect(presOverlay).toContainText("Slide 2: Crate Mindmap")

    // Exit Presentation Mode with Escape
    await page.keyboard.press("Escape")
    await expect(presOverlay).toBeHidden()
    await health.assertHealthy("presentation")

    // 11. Trigger Export SVG and verify valid <svg> output via RPC + download
    const rpcPromise = page.waitForResponse(async (res) => {
      if (!res.url().includes("/api/rpc") || res.request().method() !== "POST") return false
      const body = res.request().postData() ?? ""
      return body.includes("exportCanvasSvg")
    })
    const downloadPromise = page.waitForEvent("download")

    await page.getByTestId("btn-export-svg").click()
    const [rpcRes, download] = await Promise.all([rpcPromise, downloadPromise])
    expect(rpcRes.ok()).toBe(true)

    const rpcJson = await rpcRes.json()
    const svgFromRpc: string = rpcJson?.data?.value?.contentUtf8 ?? ""
    expect(svgFromRpc).toContain("<svg")
    expect(svgFromRpc).toContain("</svg>")

    expect(download.suggestedFilename()).toMatch(/\.svg$/i)
    const downloadPath = await download.path()
    expect(downloadPath).toBeTruthy()
    const downloadedSvg = fs.readFileSync(downloadPath!, "utf-8")
    expect(downloadedSvg).toContain("<svg")
    expect(downloadedSvg).toContain("</svg>")

    await health.assertHealthy("final")
  })
})
