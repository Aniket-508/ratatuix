import { createSignal, onCleanup, useContext } from "solid-js/dist/solid.js"
import type { Accessor } from "solid-js"
import type { EventPayload, TerminalSize } from "@ratatuix/native"
import type { NativeRenderer } from "@ratatuix/native/runtime"

import { getActiveHost, RendererContext } from "./renderer-context.js"
import { eventRegistry } from "./runtime.js"

function requiredHost() {
  const host = useContext(RendererContext) ?? getActiveHost()
  if (!host) throw new Error("Ratatuix Solid hook used outside render()")
  return host
}

export function useRenderer(): NativeRenderer {
  return requiredHost().renderer
}

export function onResize(handler: (size: TerminalSize) => void): void {
  const unsubscribe = eventRegistry.subscribe("resize", (event) => {
    if (event.width === undefined || event.height === undefined) return
    handler({ width: event.width, height: event.height })
  })
  onCleanup(unsubscribe)
}

export function useTerminalDimensions(): Accessor<TerminalSize> {
  const renderer = useRenderer()
  const [size, setSize] = createSignal<TerminalSize>(
    renderer.getWindowSize?.() ?? { width: 0, height: 0 },
  )
  onResize(setSize)
  return size
}

export interface KeyboardOptions {
  event?: "keyDown" | "keyUp"
}

export function useKeyboard(
  handler: (event: EventPayload) => void,
  options: KeyboardOptions = {},
): void {
  const unsubscribe = requiredHost().addRootEventListener(
    options.event ?? "keyDown",
    handler,
  )
  onCleanup(unsubscribe)
}

export function usePaste(handler: (event: EventPayload) => void): void {
  const unsubscribe = requiredHost().addRootEventListener("paste", handler)
  onCleanup(unsubscribe)
}
