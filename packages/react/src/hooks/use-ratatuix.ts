import { createContext, useContext } from "react"
import type { NativeRenderer } from "../types/host.js"

export interface RatatuixContextValue {
  renderer: NativeRenderer | null
}

export const RatatuixContext = createContext<RatatuixContextValue>({ renderer: null })

export function useRatatuix(): NativeRenderer | null {
  return useContext(RatatuixContext).renderer
}

export function useRatatuixRequired(): NativeRenderer {
  const renderer = useRatatuix()
  if (!renderer) throw new Error("useRatatuixRequired must run below ratatuix render()")
  return renderer
}
