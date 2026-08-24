/* @refresh skip */
import { createRenderer as createUniversalRenderer } from "./universal.js"
import { useContext } from "solid-js/dist/solid.js"
import type { JSX } from "solid-js"
import type { EventPayload } from "@ratatuix/native"
import type {
  HostElementType,
  NativeRenderer,
  NativeValue,
  StyleDesc,
} from "@ratatuix/native/runtime"

import {
  clearActiveHost,
  getActiveHost,
  RendererContext,
  setActiveHost,
} from "./renderer-context.js"
import { createBatchedRenderer, eventRegistry } from "./runtime.js"

const EVENT_PROPS = {
  onClick: "click",
  onMouseDown: "mouseDown",
  onMouseUp: "mouseUp",
  onMouseEnter: "mouseEnter",
  onMouseLeave: "mouseLeave",
  onMouseMove: "mouseMove",
  onKeyDown: "keyDown",
  onKeyUp: "keyUp",
  onFocus: "focus",
  onBlur: "blur",
  onScroll: "scroll",
  onPaste: "paste",
} as const

const UNIVERSAL_PROPS = new Set(["autoFocus", "tabIndex", "testId"])

type EventProp = keyof typeof EVENT_PROPS

type EventHandler = (event: EventPayload) => void

export class RatatuixNode {
  parent?: RatatuixNode
  readonly children: RatatuixNode[] = []

  constructor(
    readonly host: SolidHost,
    readonly id: number,
    readonly type: HostElementType,
    readonly textNode: boolean,
  ) {}
}

export class SolidHost {
  readonly renderer: NativeRenderer
  container?: RatatuixNode
  #nextId = 0
  #commitScheduled = false
  #disposed = false
  #rootHandlers = new Map<string, Set<EventHandler>>()

  constructor(renderer: NativeRenderer) {
    this.renderer = createBatchedRenderer(renderer)
  }

  createElement(type: HostElementType, textNode = false): RatatuixNode {
    if (this.#disposed) throw new Error("cannot create an element in a disposed Solid root")
    const node = new RatatuixNode(this, ++this.#nextId, type, textNode)
    this.renderer.createElement(node.id, type)
    this.scheduleCommit()
    return node
  }

  createContainer(): RatatuixNode {
    const container = this.createElement("div")
    this.container = container
    this.renderer.setStyle(container.id, {
      width: "100%",
      height: "100%",
      flexDirection: "column",
    })
    this.renderer.setRoot(container.id)
    this.scheduleCommit()
    return container
  }

  addRootEventListener(eventType: string, handler: EventHandler): () => void {
    const container = this.container
    if (!container) throw new Error("Solid root container has not been created")
    let handlers = this.#rootHandlers.get(eventType)
    if (!handlers) {
      handlers = new Set()
      this.#rootHandlers.set(eventType, handlers)
      const activeHandlers = handlers
      eventRegistry.register(container.id, eventType, (event) => {
        for (const activeHandler of activeHandlers) activeHandler(event)
      })
      this.renderer.setEventListener(container.id, eventType, true)
      this.scheduleCommit()
    }
    handlers.add(handler)

    return () => {
      handlers.delete(handler)
      if (handlers.size > 0) return
      this.#rootHandlers.delete(eventType)
      eventRegistry.unregister(container.id, eventType)
      this.renderer.setEventListener(container.id, eventType, false)
      this.scheduleCommit()
    }
  }

  scheduleCommit(): void {
    if (this.#disposed || this.#commitScheduled) return
    this.#commitScheduled = true
    queueMicrotask(() => {
      if (this.#commitScheduled && !this.#disposed) this.flushMutations()
    })
  }

  flushMutations(): void {
    if (this.#disposed) return
    this.#commitScheduled = false
    this.renderer.commitMutations()
  }

  dispose(container: RatatuixNode): void {
    if (this.#disposed) return
    this.#commitScheduled = false
    this.#rootHandlers.clear()
    this.renderer.destroyElement(container.id)
    this.renderer.commitMutations()
    this.#disposed = true
  }
}

function currentHost(): SolidHost {
  const host = useContext(RendererContext) ?? getActiveHost()
  if (!host) throw new Error("Ratatuix Solid element created outside render()")
  return host
}

function detachLocally(node: RatatuixNode): void {
  const parent = node.parent
  if (!parent) return
  const index = parent.children.indexOf(node)
  if (index >= 0) parent.children.splice(index, 1)
  node.parent = undefined
}

function insertHostNode(parent: RatatuixNode, node: RatatuixNode, anchor?: RatatuixNode): void {
  detachLocally(node)
  const anchorIndex = anchor ? parent.children.indexOf(anchor) : -1
  if (anchorIndex >= 0) parent.children.splice(anchorIndex, 0, node)
  else parent.children.push(node)
  node.parent = parent

  if (anchorIndex >= 0 && anchor) {
    parent.host.renderer.insertBefore(parent.id, node.id, anchor.id)
  } else {
    parent.host.renderer.appendChild(parent.id, node.id)
  }
  parent.host.scheduleCommit()
}

function removeNode(parent: RatatuixNode, node: RatatuixNode): void {
  const index = parent.children.indexOf(node)
  if (index >= 0) parent.children.splice(index, 1)
  if (node.parent === parent) node.parent = undefined
  parent.host.renderer.removeChild(parent.id, node.id)
  parent.host.scheduleCommit()

  // Solid can remove and reinsert a node while reconciling a keyed collection.
  // Defer recursive destruction until the synchronous move window has closed.
  queueMicrotask(() => {
    if (node.parent || parent.host !== node.host) return
    node.host.renderer.destroyElement(node.id)
    node.host.scheduleCommit()
  })
}

function setEventProperty(
  node: RatatuixNode,
  property: EventProp,
  value: unknown,
  previous: unknown,
): void {
  const eventType = EVENT_PROPS[property]
  if (typeof previous === "function" && previous !== value) {
    eventRegistry.unregister(node.id, eventType)
  }
  if (typeof value === "function") {
    eventRegistry.register(node.id, eventType, value as EventHandler)
  }
  node.host.renderer.setEventListener(node.id, eventType, typeof value === "function")
  node.host.scheduleCommit()
}

function setProperty<T>(node: RatatuixNode, name: string, value: T, previous?: T): void {
  if (name in EVENT_PROPS) {
    setEventProperty(node, name as EventProp, value, previous)
    return
  }

  if (name.startsWith("on:")) {
    const eventType = name.slice(3)
    if (typeof previous === "function" && previous !== value) {
      eventRegistry.unregister(node.id, eventType)
    }
    if (typeof value === "function") {
      eventRegistry.register(node.id, eventType, value as EventHandler)
    }
    node.host.renderer.setEventListener(node.id, eventType, typeof value === "function")
    node.host.scheduleCommit()
    return
  }

  if (name === "style") {
    node.host.renderer.setStyle(node.id, (value ?? {}) as StyleDesc)
    node.host.scheduleCommit()
    return
  }

  if (UNIVERSAL_PROPS.has(name)) {
    node.host.renderer.setCustomProp(node.id, name, (value ?? null) as NativeValue)
    node.host.scheduleCommit()
    return
  }

  if ((name === "text" || name === "content") && value != null) {
    node.host.renderer.setText(node.id, String(value))
    node.host.scheduleCommit()
    return
  }

  if (name === "ref" && typeof value === "function") {
    value(node)
  }
}

export const {
  render: renderUniversal,
  effect,
  memo,
  createComponent,
  createElement,
  createTextNode,
  insertNode,
  insert,
  spread,
  setProp,
  mergeProps,
  use,
} = createUniversalRenderer<RatatuixNode>({
  createElement(tag): RatatuixNode {
    if (tag !== "div" && tag !== "text") {
      throw new Error(`unknown Ratatuix Solid element <${tag}>`)
    }
    return currentHost().createElement(tag)
  },

  createTextNode(value): RatatuixNode {
    const node = currentHost().createElement("text", true)
    node.host.renderer.setText(node.id, String(value))
    node.host.scheduleCommit()
    return node
  },

  replaceText(node, value): void {
    node.host.renderer.setText(node.id, String(value))
    node.host.scheduleCommit()
  },

  isTextNode(node): boolean {
    return node.textNode
  },

  setProperty,
  insertNode: insertHostNode,
  removeNode,

  getParentNode(node): RatatuixNode | undefined {
    return node.parent
  },

  getFirstChild(node): RatatuixNode | undefined {
    return node.children[0]
  },

  getNextSibling(node): RatatuixNode | undefined {
    const parent = node.parent
    if (!parent) return undefined
    const index = parent.children.indexOf(node)
    return index < 0 ? undefined : parent.children[index + 1]
  },
})

export interface SolidRoot {
  readonly host: SolidHost
  readonly container: RatatuixNode
  flush(): void
  dispose(): void
}

export function createSolidRoot(
  renderer: NativeRenderer,
  node: () => JSX.Element,
): SolidRoot {
  eventRegistry.clearElements()
  const host = new SolidHost(renderer)
  const container = host.createContainer()
  let disposed = false

  setActiveHost(host)
  let disposeSolid: () => void
  try {
    disposeSolid = renderUniversal(
      () =>
        createComponent(RendererContext.Provider, {
          value: host,
          get children() {
            return createComponent(node as () => RatatuixNode, {})
          },
        }) as RatatuixNode,
      container,
    )
    host.flushMutations()
  } catch (error) {
    host.dispose(container)
    clearActiveHost(host)
    eventRegistry.clearElements()
    throw error
  }

  return {
    host,
    container,
    flush(): void {
      host.flushMutations()
    },
    dispose(): void {
      if (disposed) return
      disposed = true
      disposeSolid()
      host.dispose(container)
      clearActiveHost(host)
      eventRegistry.clearElements()
    },
  }
}
