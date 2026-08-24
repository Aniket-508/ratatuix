import ReactReconciler from "react-reconciler"
import { hostConfig } from "./host-config.js"

// @types/react-reconciler trails React's private HostConfig generic list. The
// runtime object above follows React 19's reconciler README and gpuix's working
// 0.31 host; keeping the cast at this one boundary prevents `any` leaking out.
export const reconciler = ReactReconciler(hostConfig as never)

try {
  reconciler.injectIntoDevTools({
    bundleType: process.env.NODE_ENV === "production" ? 0 : 1,
    version: "0.1.0",
    rendererPackageName: "@ratatuix/react",
  })
} catch {
  // DevTools are optional in Bun and plain Node.
}
