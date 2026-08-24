import type { ReactNode } from "react"
import { TestRatatuixRenderer } from "@ratatuix/native"
import type { EventPayload, TerminalSize } from "@ratatuix/native"

import { createRoot, flushSync } from "./reconciler/renderer.js"
import { handleRatatuixEvent } from "./reconciler/event-registry.js"
import type { NativeRenderer } from "./types/host.js"

export interface TestElement {
  id: number
  type: string
  testId?: string
  text?: string
  bounds?: { x: number; y: number; width: number; height: number }
  children?: TestElement[]
}

/** Native TestBackend plus synchronous React event dispatch. */
export class TestRenderer implements NativeRenderer {
  readonly native: TestRatatuixRenderer

  constructor(width = 80, height = 24) {
    this.native = new TestRatatuixRenderer(width, height)
  }

  createElement(id: number, elementType: string): void {
    this.native.createElement(id, elementType)
  }
  destroyElement(id: number): number[] {
    return this.native.destroyElement(id)
  }
  appendChild(parentId: number, childId: number): void {
    this.native.appendChild(parentId, childId)
  }
  removeChild(parentId: number, childId: number): void {
    this.native.removeChild(parentId, childId)
  }
  insertBefore(parentId: number, childId: number, beforeId: number): void {
    this.native.insertBefore(parentId, childId, beforeId)
  }
  setStyle(id: number, style: string | object): void {
    this.native.setStyle(id, typeof style === "string" ? style : JSON.stringify(style))
  }
  setText(id: number, content: string): void {
    this.native.setText(id, content)
  }
  setEventListener(id: number, eventType: string, hasHandler: boolean): void {
    this.native.setEventListener(id, eventType, hasHandler)
  }
  setRoot(id: number): void {
    this.native.setRoot(id)
  }
  setCustomProp(
    id: number,
    key: string,
    value: string | object | number | boolean | null,
  ): void {
    this.native.setCustomProp(id, key, JSON.stringify(value ?? null))
  }
  commitMutations(): void {
    this.native.commitMutations()
  }
  applyBatch(json: string): number[] {
    return this.native.applyBatch(json)
  }

  /** Returns false when the retained revision was already painted. */
  flush(): boolean {
    return this.native.flush()
  }

  resize(width: number, height: number): void {
    this.native.resize(width, height)
  }

  getWindowSize(): TerminalSize {
    return this.native.getWindowSize()
  }

  getDrawCount(): number {
    return this.native.getDrawCount()
  }

  getScreenLines(): string[] {
    return this.native.getScreenLines()
  }

  getScreenText(): string {
    return this.native.getScreenText()
  }

  getAllText(): string[] {
    return this.native.getAllText()
  }

  getPaintedText(): string[] {
    return this.native.getPaintedText()
  }

  getTree(): TestElement | null {
    return JSON.parse(this.native.getTreeJson()) as TestElement | null
  }

  getElementBounds(id: number): [number, number, number, number] | null {
    const bounds = this.native.getElementBounds(id)
    if (!bounds) return null
    return bounds as [number, number, number, number]
  }

  getRootId(): number | null {
    return this.native.getRootId()
  }

  focusElement(elementId: number): void {
    this.native.focusElement(elementId)
    this.dispatchNativeEvents()
  }

  getFocusedElement(): number | null {
    return this.native.getFocusedElement()
  }

  scrollTo(elementId: number, x: number, y: number): void {
    this.native.scrollTo(elementId, x, y)
  }

  getScrollOffset(elementId: number): number[] | null {
    return this.native.getScrollOffset(elementId)
  }

  simulateClick(x: number, y: number): void {
    this.native.flush()
    this.native.simulateClick(x, y)
    this.dispatchNativeEvents()
    this.native.flush()
  }

  simulateKey(key: string): void {
    this.native.simulateKey(key)
    this.dispatchNativeEvents()
    this.native.flush()
  }

  getByTestId(testId: string): TestLocator {
    return new TestLocator(this, (element) => element.testId === testId, `testId=${JSON.stringify(testId)}`)
  }

  getByText(text: string): TestLocator {
    return new TestLocator(this, (element) => element.text === text, `text=${JSON.stringify(text)}`)
  }

  getByType(type: string): TestLocator {
    return new TestLocator(this, (element) => element.type === type, `type=${JSON.stringify(type)}`)
  }

  private dispatchNativeEvents(): void {
    for (;;) {
      const events = this.native.drainEvents()
      if (events.length === 0) return
      for (const event of events) {
        flushSync(() => handleRatatuixEvent(event))
      }
    }
  }
}

type Predicate = (element: TestElement) => boolean

export class TestLocator {
  constructor(
    private readonly renderer: TestRenderer,
    private readonly predicate: Predicate,
    private readonly description: string,
  ) {}

  element(): TestElement {
    const root = this.renderer.getTree()
    const matches = root ? collect(root, this.predicate) : []
    if (matches.length !== 1) {
      throw new Error(`expected exactly one ${this.description}, found ${matches.length}`)
    }
    return matches[0]
  }

  click(): void {
    const element = this.element()
    if (!element.bounds) throw new Error(`${this.description} has not been painted`)
    const x = element.bounds.x + Math.floor(element.bounds.width / 2)
    const y = element.bounds.y + Math.floor(element.bounds.height / 2)
    this.renderer.simulateClick(x, y)
  }

  press(key: string): void {
    const element = this.element()
    this.renderer.focusElement(element.id)
    this.renderer.simulateKey(key)
  }
}

function collect(root: TestElement, predicate: Predicate): TestElement[] {
  const matches: TestElement[] = []
  const visit = (element: TestElement): void => {
    if (predicate(element)) matches.push(element)
    for (const child of element.children ?? []) visit(child)
  }
  visit(root)
  return matches
}

export interface TestRoot {
  renderer: TestRenderer
  render(node: ReactNode): void
  unmount(): void
}

export function createTestRoot(options: { width?: number; height?: number } = {}): TestRoot {
  const renderer = new TestRenderer(options.width ?? 80, options.height ?? 24)
  const root = createRoot(renderer)
  return {
    renderer,
    render(node): void {
      flushSync(() => root.render(node))
      renderer.flush()
    },
    unmount(): void {
      root.unmount()
      renderer.flush()
    },
  }
}

export type { EventPayload }
