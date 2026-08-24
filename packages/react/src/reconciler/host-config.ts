import { createContext } from "react"
import type { ReactContext } from "react-reconciler"
import { DefaultEventPriority } from "react-reconciler/constants.js"

import type {
  Container,
  ElementType,
  HostContext,
  Instance,
  NativeRenderer,
  Props,
  PublicInstance,
  TextInstance,
} from "../types/host.js"
import {
  registerEventHandler,
  unregisterEventHandler,
  unregisterEventHandlers,
} from "./event-registry.js"

const NoEventPriority = 0
let elementIdCounter = 0
let currentUpdatePriority = NoEventPriority
let nativeRenderer: NativeRenderer | null = null

export function setNativeRenderer(renderer: NativeRenderer): void {
  nativeRenderer = renderer
}

export function resetIdCounter(): void {
  elementIdCounter = 0
}

function nextId(): number {
  return ++elementIdCounter
}

function renderer(): NativeRenderer {
  if (!nativeRenderer) {
    throw new Error("ratatuix renderer not set; call createRoot(renderer) first")
  }
  return nativeRenderer
}

const EVENT_PROPS = [
  ["onClick", "click"],
  ["onMouseDown", "mouseDown"],
  ["onMouseUp", "mouseUp"],
  ["onMouseEnter", "mouseEnter"],
  ["onMouseLeave", "mouseLeave"],
  ["onMouseMove", "mouseMove"],
  ["onKeyDown", "keyDown"],
  ["onKeyUp", "keyUp"],
  ["onFocus", "focus"],
  ["onBlur", "blur"],
  ["onScroll", "scroll"],
  ["onPaste", "paste"],
] as const

const EVENT_PROP_NAMES: Record<string, true> = Object.fromEntries(
  EVENT_PROPS.map(([name]) => [name, true] as const),
)

function syncEventListeners(id: number, props: Props): void {
  const native = renderer()
  for (const [propName, eventType] of EVENT_PROPS) {
    const handler = props[propName]
    if (!handler) continue
    registerEventHandler(id, eventType, handler)
    native.setEventListener(id, eventType, true)
  }
}

function diffEventListeners(id: number, oldProps: Props, newProps: Props): void {
  const native = renderer()
  for (const [propName, eventType] of EVENT_PROPS) {
    const oldHandler = oldProps[propName]
    const newHandler = newProps[propName]
    if (oldHandler && !newHandler) {
      unregisterEventHandler(id, eventType)
      native.setEventListener(id, eventType, false)
    } else if (newHandler && newHandler !== oldHandler) {
      registerEventHandler(id, eventType, newHandler)
      if (!oldHandler) native.setEventListener(id, eventType, true)
    }
  }
}

function sendStyle(id: number, props: Props): void {
  if (!props.style || Object.keys(props.style).length === 0) return
  renderer().setStyle(id, props.style)
}

const RESERVED_PROPS: Record<string, true> = {
  style: true,
  className: true,
  children: true,
  key: true,
  ref: true,
}
const UNIVERSAL_PROPS: Record<string, true> = {
  autoFocus: true,
  tabIndex: true,
  testId: true,
}

function isReservedProp(name: string): boolean {
  return RESERVED_PROPS[name] || EVENT_PROP_NAMES[name]
}

function serializable(value: unknown): string | object | number | boolean | null {
  if (value === undefined || typeof value === "function") return null
  if (
    value === null ||
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean" ||
    typeof value === "object"
  ) {
    return value
  }
  return null
}

function syncCustomProps(id: number, props: Props): void {
  const native = renderer()
  for (const [key, value] of Object.entries(props)) {
    if (isReservedProp(key) || !UNIVERSAL_PROPS[key]) continue
    native.setCustomProp(id, key, serializable(value))
  }
}

function diffCustomProps(id: number, oldProps: Props, newProps: Props): void {
  const native = renderer()
  for (const [key, value] of Object.entries(newProps)) {
    if (isReservedProp(key) || !UNIVERSAL_PROPS[key]) continue
    if (oldProps[key as keyof Props] !== value) {
      native.setCustomProp(id, key, serializable(value))
    }
  }
  for (const key of Object.keys(oldProps)) {
    if (isReservedProp(key) || !UNIVERSAL_PROPS[key]) continue
    if (!(key in newProps)) native.setCustomProp(id, key, null)
  }
}

export const hostConfig = {
  supportsMutation: true,
  supportsPersistence: false,
  supportsHydration: false,

  createInstance(
    type: ElementType,
    props: Props,
    _root: Container,
    _hostContext: HostContext,
  ): Instance {
    const id = nextId()
    const native = renderer()
    native.createElement(id, type)
    sendStyle(id, props)
    syncEventListeners(id, props)
    syncCustomProps(id, props)
    return { id, type, props }
  },

  createTextInstance(
    text: string,
    _root: Container,
    _hostContext: HostContext,
  ): TextInstance {
    const id = nextId()
    const native = renderer()
    native.createElement(id, "text")
    native.setText(id, text)
    return { id, text }
  },

  appendInitialChild(parent: Instance, child: Instance | TextInstance): void {
    renderer().appendChild(parent.id, child.id)
  },
  appendChild(parent: Instance, child: Instance | TextInstance): void {
    renderer().appendChild(parent.id, child.id)
  },
  removeChild(parent: Instance, child: Instance | TextInstance): void {
    renderer().removeChild(parent.id, child.id)
  },
  insertBefore(
    parent: Instance,
    child: Instance | TextInstance,
    before: Instance | TextInstance,
  ): void {
    renderer().insertBefore(parent.id, child.id, before.id)
  },

  appendChildToContainer(container: Container, child: Instance): void {
    container.renderer.setRoot(child.id)
  },
  insertInContainerBefore(_container: Container, _child: Instance, _before: Instance): void {},
  removeChildFromContainer(_container: Container, child: Instance): void {
    for (const id of renderer().destroyElement(child.id)) unregisterEventHandlers(id)
  },

  prepareForCommit(_container: Container): null {
    return null
  },
  /** The single JS -> Rust FFI crossing for this React commit. */
  resetAfterCommit(_container: Container): void {
    renderer().commitMutations()
  },

  getRootHostContext(_container: Container): HostContext {
    return { isInsideText: false }
  },
  getChildHostContext(parent: HostContext, type: ElementType): HostContext {
    return { ...parent, isInsideText: type === "text" }
  },
  shouldSetTextContent(): boolean {
    // Every raw string becomes a real retained `text` node. This keeps text
    // updates on the fine-grained setText mutation path.
    return false
  },

  finalizeInitialChildren(): boolean {
    return false
  },
  commitMount(): void {},
  commitUpdate(
    instance: Instance,
    _type: ElementType,
    oldProps: Props,
    newProps: Props,
  ): void {
    // Resend the small complete style object. Rust compares before storing, so
    // same-style React commits do not trigger terminal redraws.
    renderer().setStyle(instance.id, newProps.style ?? {})
    diffEventListeners(instance.id, oldProps, newProps)
    diffCustomProps(instance.id, oldProps, newProps)
    instance.props = newProps
  },
  commitTextUpdate(instance: TextInstance, _oldText: string, newText: string): void {
    renderer().setText(instance.id, newText)
    instance.text = newText
  },

  hideInstance(instance: Instance): void {
    renderer().setStyle(instance.id, { visibility: "hidden" })
  },
  unhideInstance(instance: Instance): void {
    renderer().setStyle(instance.id, instance.props.style ?? {})
  },
  hideTextInstance(): void {},
  unhideTextInstance(): void {},
  clearContainer(): void {},

  scheduleTimeout: setTimeout,
  cancelTimeout: clearTimeout,
  noTimeout: -1,
  supportsMicrotasks: true,
  scheduleMicrotask: queueMicrotask,
  shouldAttemptEagerTransition(): boolean {
    return false
  },

  setCurrentUpdatePriority(priority: number): void {
    currentUpdatePriority = priority
  },
  getCurrentUpdatePriority(): number {
    return currentUpdatePriority
  },
  resolveUpdatePriority(): number {
    return currentUpdatePriority || DefaultEventPriority
  },

  maySuspendCommit(): boolean {
    return false
  },
  NotPendingTransition: null,
  HostTransitionContext: createContext(null) as unknown as ReactContext<null>,
  resetFormInstance(): void {},
  requestPostPaintCallback(): void {},
  trackSchedulerEvent(): void {},
  resolveEventType(): null {
    return null
  },
  resolveEventTimeStamp(): number {
    return -1.1
  },
  preloadInstance(): boolean {
    return true
  },
  startSuspendingCommit(): void {},
  suspendInstance(): void {},
  waitForCommitToBeReady(): null {
    return null
  },

  detachDeletedInstance(instance: Instance): void {
    for (const id of renderer().destroyElement(instance.id)) unregisterEventHandlers(id)
  },
  getPublicInstance(instance: Instance): PublicInstance {
    return instance
  },

  preparePortalMount(): void {},
  isPrimaryRenderer: true,
  getInstanceFromNode(): null {
    return null
  },
  beforeActiveInstanceBlur(): void {},
  afterActiveInstanceBlur(): void {},
  prepareScopeUpdate(): void {},
  getInstanceFromScope(): null {
    return null
  },
}
