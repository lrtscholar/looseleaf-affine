import { StrictMode } from "react"
import { createRoot } from "react-dom/client"

import "./index.css"
import { InkProvider } from "@/lib/ink/react"
import { TooltipProvider } from "@/components/ui/tooltip"
import { Toaster } from "@/components/ui/sonner"
import App from "./App"

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <InkProvider textures={["linen"]}>
      <TooltipProvider>
        <App />
      </TooltipProvider>
      <Toaster />
    </InkProvider>
  </StrictMode>,
)
