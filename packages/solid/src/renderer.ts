import { RatatuixRenderer } from "@ratatuix/native"
import type { EventPayload, TerminalOptions } from "@ratatuix/native"
import { installProcessCleanup } from "@ratatuix/native/runtime"
import type { NativeRenderer } from "@ratatuix/native/runtime"
import type { JSX } from "solid-js"

import { createSolidRoot } from "./reconciler.js"
import type { SolidRoot } from "./reconciler.js"
import { eventRegistry } from "./runtime.js"

export function createRenderer(onEvent?: (event: EventPayload) => void): RatatuixRenderer {
  return new RatatuixRenderer((error, event) => {
    if (error) {
      queueMicrotask(() => {
        throw error
      })
      return
    }
    eventRegistry.dispatch(event)
    onEvent?.(event)
  })
}

export interface Root {
  readonly renderer: NativeRenderer
  readonly solid: SolidRoot
  flush(): void
  dispose(): void
}

export function createRoot(renderer: NativeRenderer, node: () => JSX.Element): Root {
  const solid = createSolidRoot(renderer, node)
  let disposed = false
  return {
    renderer,
    solid,
    flush(): void {
      solid.flush()
    },
    dispose(): void {
      if (disposed) return
      disposed = true
      solid.dispose()
    },
  }
}

export interface RenderOptions extends TerminalOptions {
  onEvent?: (event: EventPayload) => void
  renderer?: NativeRenderer
}

const RENDER_HOST_KEY = "__ratatuixSolidRenderHost"

type RenderSlot = {
  renderer?: NativeRenderer
  root?: Root
  cleanupProcess?: () => void
}

function renderSlot(): RenderSlot {
  const existing = Reflect.get(globalThis, RENDER_HOST_KEY) as RenderSlot | undefined
  if (existing) return existing
  const created: RenderSlot = {}
  Reflect.set(globalThis, RENDER_HOST_KEY, created)
  return created
}

/** Mount a Solid component tree. Later calls remount on the same native TTY. */
export function render(node: () => JSX.Element, options: RenderOptions = {}): Root {
  const { onEvent, renderer: injected, ...terminalOptions } = options
  const slot = renderSlot()
  if (!slot.renderer) {
    if (injected) {
      slot.renderer = injected
    } else {
      const native = createRenderer(onEvent)
      native.init(terminalOptions)
      slot.renderer = native
      slot.cleanupProcess = installProcessCleanup(native)
    }
  }

  const renderer = slot.renderer
  if (!renderer) throw new Error("Ratatuix Solid renderer failed to initialize")
  slot.root?.dispose()
  const root = createRoot(renderer, node)
  slot.root = root
  return root
}

export function shutdown(): void {
  const slot = Reflect.get(globalThis, RENDER_HOST_KEY) as RenderSlot | undefined
  if (!slot) return
  slot.root?.dispose()
  slot.root = undefined
  slot.renderer?.shutdown?.()
  slot.cleanupProcess?.()
  Reflect.deleteProperty(globalThis, RENDER_HOST_KEY)
}

export function resetRender(): void {
  const slot = Reflect.get(globalThis, RENDER_HOST_KEY) as RenderSlot | undefined
  slot?.root?.dispose()
  slot?.cleanupProcess?.()
  Reflect.deleteProperty(globalThis, RENDER_HOST_KEY)
}
