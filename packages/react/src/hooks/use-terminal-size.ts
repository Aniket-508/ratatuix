import { useEffect, useState } from "react"
import type { TerminalSize } from "../types/host.js"
import { subscribeNativeEvent } from "../reconciler/event-registry.js"
import { useRatatuix } from "./use-ratatuix.js"

const EMPTY_SIZE: TerminalSize = { width: 0, height: 0 }

export function useTerminalSize(): TerminalSize {
  const renderer = useRatatuix()
  const [size, setSize] = useState<TerminalSize>(() => renderer?.getWindowSize?.() ?? EMPTY_SIZE)

  useEffect(() => {
    setSize(renderer?.getWindowSize?.() ?? EMPTY_SIZE)
    return subscribeNativeEvent("resize", (event) => {
      if (event.width === undefined || event.height === undefined) return
      setSize({ width: event.width, height: event.height })
    })
  }, [renderer])

  return size
}
