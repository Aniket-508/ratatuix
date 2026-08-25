import { TestRatatuixRenderer } from "@ratatuix/native"
import type { TerminalSize } from "@ratatuix/native"
import type { JSX } from "solid-js"

import { createRoot } from "./renderer.js"
import type { Root } from "./renderer.js"
import { eventRegistry } from "./runtime.js"

export interface TestElement {
  id: number
  type: string
  testId?: string
  text?: string
  bounds?: { x: number; y: number; width: number; height: number }
  children?: TestElement[]
}

export interface TestRenderOptions {
  width?: number
  height?: number
}

export class SolidTestRenderer {
  constructor(
    readonly native: TestRatatuixRenderer,
    private readonly root: Root,
  ) {}

  flush(): boolean {
    this.root.flush()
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
    return bounds ? (bounds as [number, number, number, number]) : null
  }

  getRootId(): number | null {
    return this.native.getRootId()
  }

  getFocusedElement(): number | null {
    return this.native.getFocusedElement()
  }

  getScrollOffset(elementId: number): number[] | null {
    return this.native.getScrollOffset(elementId)
  }

  scrollTo(elementId: number, x: number, y: number): void {
    this.native.scrollTo(elementId, x, y)
    this.flush()
  }

  simulateClick(x: number, y: number): void {
    this.native.flush()
    this.native.simulateClick(x, y)
    this.dispatchNativeEvents()
  }

  simulateKey(key: string): void {
    this.native.simulateKey(key)
    this.dispatchNativeEvents()
  }

  focusElement(elementId: number): void {
    this.native.focusElement(elementId)
    this.dispatchNativeEvents()
  }

  getByTestId(testId: string): TestLocator {
    return new TestLocator(
      this,
      (element) => element.testId === testId,
      `testId=${JSON.stringify(testId)}`,
    )
  }

  getByText(text: string): TestLocator {
    return new TestLocator(
      this,
      (element) => element.text === text,
      `text=${JSON.stringify(text)}`,
    )
  }

  getByType(type: string): TestLocator {
    return new TestLocator(
      this,
      (element) => element.type === type,
      `type=${JSON.stringify(type)}`,
    )
  }

  dispose(): void {
    this.root.dispose()
    this.native.flush()
  }

  private dispatchNativeEvents(): void {
    for (;;) {
      const events = this.native.drainEvents()
      if (events.length === 0) break
      for (const event of events) eventRegistry.dispatch(event)
    }
    this.root.flush()
    this.native.flush()
  }
}

type Predicate = (element: TestElement) => boolean

export class TestLocator {
  constructor(
    private readonly renderer: SolidTestRenderer,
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

export interface SolidTestRoot {
  readonly root: Root
  readonly renderer: SolidTestRenderer
  flush(): boolean
  dispose(): void
}

export function testRender(
  node: () => JSX.Element,
  options: TestRenderOptions = {},
): SolidTestRoot {
  const native = new TestRatatuixRenderer(options.width ?? 80, options.height ?? 24)
  const root = createRoot(native, node)
  const renderer = new SolidTestRenderer(native, root)
  native.flush()
  return {
    root,
    renderer,
    flush: () => renderer.flush(),
    dispose: () => renderer.dispose(),
  }
}

export const createTestRoot = testRender
