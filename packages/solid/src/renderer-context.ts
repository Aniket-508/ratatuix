import { createContext } from "solid-js/dist/solid.js"
import type { SolidHost } from "./reconciler.js"

export const RendererContext = createContext<SolidHost>()

// Bun can resolve compiler-injected and application imports through distinct
// module identities. Context remains the primary path; a Symbol.for slot keeps
// both identities on the same single terminal root.
const activeHostKey = Symbol.for("ratatuix.solid.active-host")
type GlobalHostState = typeof globalThis & {
  [activeHostKey]?: SolidHost
}

export function setActiveHost(host: SolidHost): void {
  const state = globalThis as GlobalHostState
  state[activeHostKey] = host
}

export function clearActiveHost(host: SolidHost): void {
  const state = globalThis as GlobalHostState
  if (state[activeHostKey] === host) delete state[activeHostKey]
}

export function getActiveHost(): SolidHost | undefined {
  return (globalThis as GlobalHostState)[activeHostKey]
}
