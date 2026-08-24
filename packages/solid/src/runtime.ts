import type { EventPayload } from "@ratatuix/native"
import { EventRegistry, wrapWithBatching } from "@ratatuix/native/runtime"
import type { NativeRenderer } from "@ratatuix/native/runtime"

export const eventRegistry = new EventRegistry<EventPayload>()

export function createBatchedRenderer(renderer: NativeRenderer): NativeRenderer {
  return wrapWithBatching(renderer, {
    onDestroyed: (elementId) => eventRegistry.unregisterElement(elementId),
  })
}
