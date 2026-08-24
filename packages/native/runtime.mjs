const BATCHED_METHODS = Object.freeze({
  createElement: true,
  appendChild: true,
  removeChild: true,
  insertBefore: true,
  setStyle: true,
  setText: true,
  setEventListener: true,
  setRoot: true,
  setCustomProp: true,
})

/** Dynamic event closures keyed by retained numeric element ID. */
export class EventRegistry {
  #handlers = new Map()
  #globalHandlers = new Map()

  dispatch(event) {
    this.#handlers.get(event.elementId)?.get(event.eventType)?.(event)
    for (const handler of this.#globalHandlers.get(event.eventType) ?? []) handler(event)
  }

  register(elementId, eventType, handler) {
    let elementHandlers = this.#handlers.get(elementId)
    if (!elementHandlers) {
      elementHandlers = new Map()
      this.#handlers.set(elementId, elementHandlers)
    }
    elementHandlers.set(eventType, handler)
  }

  unregister(elementId, eventType) {
    const elementHandlers = this.#handlers.get(elementId)
    if (!elementHandlers) return
    elementHandlers.delete(eventType)
    if (elementHandlers.size === 0) this.#handlers.delete(elementId)
  }

  unregisterElement(elementId) {
    this.#handlers.delete(elementId)
  }

  clearElements() {
    this.#handlers.clear()
  }

  subscribe(eventType, handler) {
    let eventHandlers = this.#globalHandlers.get(eventType)
    if (!eventHandlers) {
      eventHandlers = new Set()
      this.#globalHandlers.set(eventType, eventHandlers)
    }
    eventHandlers.add(handler)
    return () => {
      eventHandlers.delete(handler)
      if (eventHandlers.size === 0) this.#globalHandlers.delete(eventType)
    }
  }
}

/**
 * Queue DOM-like mutations and cross napi once at a host commit boundary.
 * The queue remains intact if applyBatch throws, preventing a silent JS/Rust
 * state split. Successful application clears the queue before cleanup hooks.
 */
export function wrapWithBatching(inner, options = {}) {
  if (typeof inner.applyBatch !== "function") {
    return new Proxy(inner, {
      get(target, property) {
        if (property === "setStyle") {
          return (id, style) => {
            target.setStyle(id, typeof style === "string" ? style : JSON.stringify(style))
          }
        }
        if (property === "setCustomProp") {
          return (id, key, value) => {
            target.setCustomProp(id, key, JSON.stringify(value ?? null))
          }
        }
        const value = Reflect.get(target, property)
        return typeof value === "function" ? value.bind(target) : value
      },
    })
  }

  let queue = []
  return new Proxy(inner, {
    get(target, property) {
      if (property === "commitMutations") {
        return () => {
          if (queue.length === 0) {
            target.commitMutations()
            return
          }
          const destroyedIds = target.applyBatch(JSON.stringify(queue))
          queue = []
          for (const id of destroyedIds) options.onDestroyed?.(id)
        }
      }

      if (property === "destroyElement") {
        return (id) => {
          queue.push(["destroyElement", id])
          return []
        }
      }

      if (property === "setCustomProp") {
        return (...args) => {
          queue.push(["setCustomPropValue", ...args])
        }
      }

      if (typeof property === "string" && BATCHED_METHODS[property]) {
        return (...args) => {
          queue.push([property, ...args])
        }
      }

      const value = Reflect.get(target, property)
      return typeof value === "function" ? value.bind(target) : value
    },
  })
}

/** Install process hooks that always restore a renderer-owned terminal. */
export function installProcessCleanup(renderer) {
  let restored = false
  const restore = () => {
    if (restored) return
    restored = true
    renderer.shutdown?.()
  }
  const interrupt = () => {
    restore()
    process.exit(130)
  }
  const terminate = () => {
    restore()
    process.exit(143)
  }
  process.once("exit", restore)
  process.once("SIGINT", interrupt)
  process.once("SIGTERM", terminate)
  return () => {
    process.off("exit", restore)
    process.off("SIGINT", interrupt)
    process.off("SIGTERM", terminate)
  }
}
