import type * as React from "react"

import { WorkbenchShell } from "@/features/shell"
import { WorkspaceProvider } from "@/store/workspaceStore"

export default function App(): React.JSX.Element {
  return (
    <WorkspaceProvider>
      <WorkbenchShell />
    </WorkspaceProvider>
  )
}
