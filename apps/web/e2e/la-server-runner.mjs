import { spawn } from "node:child_process"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { fileURLToPath } from "node:url"

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const webRoot = path.resolve(__dirname, "..")
const repoRoot = path.resolve(webRoot, "..", "..")

const exe = process.platform === "win32" ? "la-server.exe" : "la-server"
const debugBin = path.join(repoRoot, "target", "debug", exe)
const releaseBin = path.join(repoRoot, "target", "release", exe)
const serverBin = process.env.LA_SERVER_BIN || (fs.existsSync(debugBin) ? debugBin : releaseBin)

if (!fs.existsSync(serverBin)) {
  console.error(`[la-server-runner] Binary not found at ${serverBin}. Run \`cargo build -p la-server\` first.`)
  process.exit(1)
}

const webDist = path.join(webRoot, "dist")
if (!fs.existsSync(path.join(webDist, "index.html"))) {
  console.error(`[la-server-runner] Web bundle not found at ${webDist}. Run \`npm run build\` first.`)
  process.exit(1)
}

const port = process.env.LA_E2E_PORT || "14180"
const host = process.env.LA_E2E_HOST || "127.0.0.1"
const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), "looseleaf-e2e-"))

const child = spawn(
  serverBin,
  ["--host", host, "--port", port, "--data-dir", dataDir, "--web-dir", webDist],
  { stdio: "inherit" },
)

let cleanedUp = false
function cleanup(signal) {
  if (cleanedUp) return
  cleanedUp = true
  try {
    if (!child.killed) {
      child.kill(signal === "exit" ? "SIGTERM" : signal)
    }
  } catch {
    // ignore
  }
  try {
    fs.rmSync(dataDir, { recursive: true, force: true })
  } catch {
    // ignore
  }
}

process.on("SIGINT", () => {
  cleanup("SIGINT")
  process.exit(130)
})

process.on("SIGTERM", () => {
  cleanup("SIGTERM")
  process.exit(143)
})

process.on("exit", () => {
  cleanup("exit")
})

child.on("exit", (code, signal) => {
  cleanup("exit")
  if (signal) {
    process.exit(1)
  }
  process.exit(code ?? 0)
})
