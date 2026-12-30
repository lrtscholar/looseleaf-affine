import { spawn, type ChildProcess } from "node:child_process"
import fs from "node:fs"
import net from "node:net"
import os from "node:os"
import path from "node:path"
import { fileURLToPath } from "node:url"
import { expect, type Locator, type Page } from "@playwright/test"

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const webRoot = path.resolve(__dirname, "..")
const repoRoot = path.resolve(webRoot, "..", "..")

export interface HealthGuard {
  pageErrors: string[]
  consoleErrors: string[]
  failedRequests: string[]
  httpErrors: string[]
  assertHealthy: (contextLabel?: string) => Promise<void>
  reset: () => void
}

/**
 * Attaches strict listeners to a Playwright page verifying:
 * - Zero uncaught `pageerror`
 * - Zero `console.error`
 * - Zero failed network requests (especially external requests)
 * - Zero HTTP 4xx/5xx responses
 * - Zero `[data-missing]` Looseleaf hand-drawn icons
 */
export function attachHealthGuards(page: Page): HealthGuard {
  const pageErrors: string[] = []
  const consoleErrors: string[] = []
  const failedRequests: string[] = []
  const httpErrors: string[] = []

  page.on("pageerror", (err) => {
    pageErrors.push(err.stack || err.message || String(err))
  })

  page.on("console", (msg) => {
    if (msg.type() === "error") {
      consoleErrors.push(msg.text())
    }
  })

  page.on("requestfailed", (req) => {
    const url = req.url()
    const failureText = req.failure()?.errorText ?? "unknown"
    // Ignore benign browser-aborted blob download navigations
    if (url.startsWith("blob:") && failureText.includes("ERR_ABORTED")) return
    failedRequests.push(`${req.method()} ${url} (${failureText})`)
  })

  page.on("response", (res) => {
    const status = res.status()
    const url = res.url()
    if (status >= 400) {
      httpErrors.push(`${status} ${res.request().method()} ${url}`)
    }
  })

  const assertHealthy = async (contextLabel?: string) => {
    const prefix = contextLabel ? `[${contextLabel}] ` : ""
    expect(pageErrors, `${prefix}Unexpected pageerror(s)`).toEqual([])
    expect(consoleErrors, `${prefix}Unexpected console.error(s)`).toEqual([])
    expect(failedRequests, `${prefix}Unexpected failed request(s)`).toEqual([])
    expect(httpErrors, `${prefix}Unexpected HTTP >= 400 response(s)`).toEqual([])

    const missingIcons = await page.locator("[data-missing]").evaluateAll((els) =>
      els.map((el) => el.getAttribute("data-icon") || el.outerHTML.slice(0, 120)),
    )
    expect(missingIcons, `${prefix}Missing Looseleaf icons found`).toEqual([])
  }

  const reset = () => {
    pageErrors.length = 0
    consoleErrors.length = 0
    failedRequests.length = 0
    httpErrors.length = 0
  }

  return { pageErrors, consoleErrors, failedRequests, httpErrors, assertHealthy, reset }
}

export async function waitForWorkspaceReady(page: Page, url = "/"): Promise<void> {
  await page.goto(url, { waitUntil: "domcontentloaded" })
  await expect(page.getByTestId("workbench-shell")).toBeVisible({ timeout: 20_000 })
  await page.evaluate(async () => {
    if (document.fonts && document.fonts.ready) {
      await document.fonts.ready
    }
  })
}

/**
 * Wait until all pending RPC calls settle after a user mutation before reloading.
 */
export async function waitForRpcSettled(page: Page): Promise<void> {
  await page.waitForLoadState("networkidle")
}

/**
 * Opens a seeded or user-created document from the desktop sidebar by title.
 */
export async function openDocFromSidebar(page: Page, title: string): Promise<void> {
  const sidebar = page.getByTestId("sidebar")
  const btn = sidebar.locator("button", { hasText: title }).first()
  await expect(btn).toBeVisible()
  await btn.click()
}

/**
 * Opens a document on desktop by navigating via All Docs when it might not be in root sidebar.
 */
export async function openDocViaAllDocs(page: Page, title: string): Promise<void> {
  await page.getByTestId("nav-all-docs").click()
  await expect(page.getByTestId("view-all-docs")).toBeVisible()
  const search = page.getByTestId("all-docs-search")
  await search.fill(title)
  const docBtn = page.getByTestId("view-all-docs").getByRole("button", { name: title }).first()
  await expect(docBtn).toBeVisible()
  await docBtn.click()
}

/**
 * Dispatches realistic Android / CJK IME composition events on a contenteditable element
 * so we verify `RichTextInput` never drops or corrupts composed characters.
 */
export async function dispatchImeComposition(
  locator: Locator,
  stages: string[],
  opts?: { sendKey229DuringComposition?: boolean },
): Promise<void> {
  await locator.click()
  await locator.evaluate(
    (el, { stages: steps, send229 }) => {
      const target = el as HTMLElement
      target.focus()

      // Place caret at end of existing text
      const sel = window.getSelection()
      if (sel) {
        const range = document.createRange()
        range.selectNodeContents(target)
        range.collapse(false)
        sel.removeAllRanges()
        sel.addRange(range)
      }

      const baseText = target.textContent ?? ""
      const finalText = steps[steps.length - 1] ?? ""

      target.dispatchEvent(
        new CompositionEvent("compositionstart", {
          bubbles: true,
          cancelable: true,
          data: "",
        }),
      )

      for (const partial of steps) {
        if (send229) {
          const kd = new KeyboardEvent("keydown", {
            bubbles: true,
            cancelable: true,
            key: "Process",
            isComposing: true,
          })
          Object.defineProperty(kd, "keyCode", { value: 229 })
          target.dispatchEvent(kd)
        }
        target.textContent = baseText + partial
        target.dispatchEvent(
          new CompositionEvent("compositionupdate", {
            bubbles: true,
            cancelable: true,
            data: partial,
          }),
        )
        target.dispatchEvent(
          new InputEvent("input", {
            bubbles: true,
            inputType: "insertCompositionText",
            data: partial,
            isComposing: true,
          }),
        )
      }

      // Simulate pressing Enter with keyCode 229 mid-composition (common on Android Gboard / CJK IME)
      if (send229) {
        const enterKd = new KeyboardEvent("keydown", {
          bubbles: true,
          cancelable: true,
          key: "Enter",
          isComposing: true,
        })
        Object.defineProperty(enterKd, "keyCode", { value: 229 })
        target.dispatchEvent(enterKd)
      }

      target.textContent = baseText + finalText
      target.dispatchEvent(
        new CompositionEvent("compositionend", {
          bubbles: true,
          cancelable: true,
          data: finalText,
        }),
      )
      target.dispatchEvent(
        new InputEvent("input", {
          bubbles: true,
          inputType: "insertCompositionText",
          data: finalText,
          isComposing: false,
        }),
      )
    },
    { stages, send229: Boolean(opts?.sendKey229DuringComposition) },
  )
}

async function getFreePort(): Promise<number> {
  return await new Promise((resolve, reject) => {
    const srv = net.createServer()
    srv.unref()
    srv.on("error", reject)
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address()
      if (!addr || typeof addr === "string") {
        srv.close(() => reject(new Error("Could not allocate ephemeral port")))
        return
      }
      const port = addr.port
      srv.close(() => resolve(port))
    })
  })
}

export interface IsolatedServerHandle {
  baseUrl: string
  dataDir: string
  stop: () => Promise<void>
}

/**
 * Spawns a pristine `la-server` instance backed by a brand-new temp SQLite data dir.
 * Ideal for deterministic visual screenshot capture without test-mutation residue.
 */
export async function spawnIsolatedServer(): Promise<IsolatedServerHandle> {
  const exe = process.platform === "win32" ? "la-server.exe" : "la-server"
  const debugBin = path.join(repoRoot, "target", "debug", exe)
  const releaseBin = path.join(repoRoot, "target", "release", exe)
  const serverBin = process.env.LA_SERVER_BIN || (fs.existsSync(debugBin) ? debugBin : releaseBin)
  const webDist = path.join(webRoot, "dist")

  if (!fs.existsSync(serverBin)) {
    throw new Error(`la-server binary not found at ${serverBin}`)
  }

  const port = await getFreePort()
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "looseleaf-e2e-isolated-"))
  const baseUrl = `http://127.0.0.1:${port}`

  const child: ChildProcess = spawn(
    serverBin,
    ["--host", "127.0.0.1", "--port", String(port), "--data-dir", dataDir, "--web-dir", webDist],
    { stdio: "pipe" },
  )

  const stderrChunks: string[] = []
  child.stderr?.on("data", (chunk) => stderrChunks.push(String(chunk)))

  const deadline = Date.now() + 20_000
  let healthy = false
  while (Date.now() < deadline) {
    if (child.exitCode !== null) {
      throw new Error(
        `Isolated la-server exited prematurely (code=${child.exitCode}): ${stderrChunks.join("")}`,
      )
    }
    try {
      const res = await fetch(`${baseUrl}/api/health`)
      if (res.ok) {
        healthy = true
        break
      }
    } catch {
      // retry until ready
    }
    await new Promise((r) => setTimeout(r, 80))
  }

  if (!healthy) {
    child.kill("SIGTERM")
    fs.rmSync(dataDir, { recursive: true, force: true })
    throw new Error(`Timed out waiting for isolated la-server at ${baseUrl}/api/health`)
  }

  const stop = async () => {
    await new Promise<void>((resolve) => {
      if (child.exitCode !== null) {
        resolve()
        return
      }
      child.once("exit", () => resolve())
      child.kill("SIGTERM")
      setTimeout(() => {
        try {
          if (child.exitCode === null) child.kill("SIGKILL")
        } catch {
          // ignore
        }
        resolve()
      }, 4_000)
    })
    fs.rmSync(dataDir, { recursive: true, force: true })
  }

  return { baseUrl, dataDir, stop }
}
