import type { EventPayload } from "@ratatuix/native"

const handlers = new Map<number, Map<string, (event: EventPayload) => void>>()
const globalHandlers = new Map<string, Set<(event: EventPayload) => void>>()

export function handleRatatuixEvent(event: EventPayload): void {
  handlers.get(event.elementId)?.get(event.eventType)?.(event)
  for (const handler of globalHandlers.get(event.eventType) ?? []) handler(event)
}

export function registerEventHandler(
  elementId: number,
  eventType: string,
  handler: (event: EventPayload) => void,
): void {
  let elementHandlers = handlers.get(elementId)
  if (!elementHandlers) {
    elementHandlers = new Map()
    handlers.set(elementId, elementHandlers)
  }
  elementHandlers.set(eventType, handler)
}

export function unregisterEventHandler(elementId: number, eventType: string): void {
  const elementHandlers = handlers.get(elementId)
  if (!elementHandlers) return
  elementHandlers.delete(eventType)
  if (elementHandlers.size === 0) handlers.delete(elementId)
}

export function unregisterEventHandlers(elementId: number): void {
  handlers.delete(elementId)
}
/** Subscribe to native events that are not owned by an element, such as resize. */
export function subscribeNativeEvent(
  eventType: string,
  handler: (event: EventPayload) => void,
): () => void {
  let eventHandlers = globalHandlers.get(eventType)
  if (!eventHandlers) {
    eventHandlers = new Set()
    globalHandlers.set(eventType, eventHandlers)
  }
  eventHandlers.add(handler)
  return (): void => {
    eventHandlers.delete(handler)
    if (eventHandlers.size === 0) globalHandlers.delete(eventType)
  }
}

export function clearEventHandlers(): void {
  handlers.clear()
}
