export {
  createRenderer,
  createRoot,
  flushSync,
  reconciler,
  render,
  resetRender,
  shutdown,
} from "./reconciler/renderer.js"
export type { RenderOptions, Root } from "./reconciler/renderer.js"

export { useRatatuix, useRatatuixRequired } from "./hooks/use-ratatuix.js"
export { useTerminalSize } from "./hooks/use-terminal-size.js"
export { createTestRoot, TestLocator, TestRenderer } from "./testing.js"
export type { TestElement, TestRoot } from "./testing.js"


export type {
  BorderStyle,
  Container,
  DimensionValue,
  DivProps,
  ElementType,
  EventHandler,
  Instance,
  NativeRenderer,
  Overflow,
  Props,
  PublicInstance,
  RatatuixEvent,
  RendererStats,
  StyleDesc,
  TerminalOptions,
  TerminalSize,
  TextAlign,
  TextInstance,
  TextProps,
  WhiteSpace,
} from "./types/host.js"

export { RatatuixRenderer, TestRatatuixRenderer } from "@ratatuix/native"
export type { EventModifiers, EventPayload } from "@ratatuix/native"
