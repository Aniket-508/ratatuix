import React from "react"
import type { ReactNode } from "react"
import type { OpaqueRoot } from "react-reconciler"
import { ConcurrentRoot } from "react-reconciler/constants.js"
import { RatatuixRenderer } from "@ratatuix/native"
import type { EventPayload, TerminalOptions } from "@ratatuix/native"

import { RatatuixContext } from "../hooks/use-ratatuix.js"
import type { Container, NativeRenderer } from "../types/host.js"
import { wrapWithBatching } from "./batch-renderer.js"
import { clearEventHandlers, handleRatatuixEvent } from "./event-registry.js"
import { resetIdCounter, setNativeRenderer } from "./host-config.js"
import { reconciler } from "./reconciler.js"

export function createRenderer(onEvent?: (event: EventPayload) => void): RatatuixRenderer {
  return new RatatuixRenderer((error, event) => {
    if (error) {
      // stdout/stderr would corrupt the alternate screen. Throwing restores the
      // terminal through the process exit hook instead.
      queueMicrotask(() => {
        throw error
      })
      return
    }
    handleRatatuixEvent(event)
    onEvent?.(event)
  })
}

export interface Root {
  render(node: ReactNode): void
  unmount(): void
}

export function createRoot(nativeRenderer: NativeRenderer): Root {
  let reactContainer: OpaqueRoot | null = null
  const renderer = wrapWithBatching(nativeRenderer)
  setNativeRenderer(renderer)
  clearEventHandlers()
  const container: Container = { renderer }

  // React's public types do not expose the custom-renderer overload. This is
  // the parameter order used by React 19 / react-reconciler 0.31.
  reactContainer = (reconciler.createContainer as unknown as (...args: unknown[]) => OpaqueRoot)(
    container,
    ConcurrentRoot,
    null,
    false,
    null,
    "",
    reportReactError,
    reportReactError,
    reportReactError,
    null,
  )

  return {
    render(node): void {
      if (!reactContainer) throw new Error("cannot render into an unmounted ratatuix root")
      setNativeRenderer(renderer)
      reconciler.updateContainer(
        React.createElement(
          RatatuixContext.Provider,
          { value: { renderer } },
          node,
        ),
        reactContainer,
        null,
        () => {},
      )
    },
    unmount(): void {
      if (!reactContainer) return
      const mounted = reactContainer
      flushSync(() => {
        reconciler.updateContainer(null, mounted, null, () => {})
      })
      reactContainer = null
      clearEventHandlers()
    },
  }
}

function reportReactError(error: unknown): void {
  queueMicrotask(() => {
    throw error
  })
}

const reconcilerWithFlush = reconciler as typeof reconciler & {
  flushSyncFromReconciler?: typeof reconciler.flushSync
}
export const flushSync =
  reconcilerWithFlush.flushSyncFromReconciler ?? reconcilerWithFlush.flushSync

const RENDER_HOST_KEY = "__ratatuixRenderHost"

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

export interface RenderOptions extends TerminalOptions {
  onEvent?: (event: EventPayload) => void
  /** Inject a TestRatatuixRenderer or custom host. Production creates native. */
  renderer?: NativeRenderer
}

/** Mount React. Under `bun --hot`, later calls remount on the same TTY host. */
export function render(node: ReactNode, options: RenderOptions = {}): Root {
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
  if (!renderer) throw new Error("ratatuix renderer failed to initialize")
  if (slot.root) {
    slot.root.unmount()
    resetIdCounter()
  }
  const root = createRoot(renderer)
  slot.root = root
  flushSync(() => root.render(node))
  return root
}

/** Unmount React, restore the terminal, and clear the hot-reload slot. */
export function shutdown(): void {
  const slot = Reflect.get(globalThis, RENDER_HOST_KEY) as RenderSlot | undefined
  if (!slot) return
  slot.root?.unmount()
  slot.root = undefined
  slot.renderer?.shutdown?.()
  slot.cleanupProcess?.()
  Reflect.deleteProperty(globalThis, RENDER_HOST_KEY)
}

/** Test-only reset when an injected renderer does not own terminal state. */
export function resetRender(): void {
  const slot = Reflect.get(globalThis, RENDER_HOST_KEY) as RenderSlot | undefined
  slot?.root?.unmount()
  slot?.cleanupProcess?.()
  Reflect.deleteProperty(globalThis, RENDER_HOST_KEY)
}

function installProcessCleanup(renderer: RatatuixRenderer): () => void {
  const restore = (): void => renderer.shutdown()
  const interrupt = (): void => {
    renderer.shutdown()
    process.exit(130)
  }
  const terminate = (): void => {
    renderer.shutdown()
    process.exit(143)
  }
  process.once("exit", restore)
  process.once("SIGINT", interrupt)
  process.once("SIGTERM", terminate)
  return (): void => {
    process.off("exit", restore)
    process.off("SIGINT", interrupt)
    process.off("SIGTERM", terminate)
  }
}

export { reconciler }
