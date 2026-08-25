export {
  createRenderer,
  createRoot,
  render,
  resetRender,
  shutdown,
} from "./renderer.js"
export type { RenderOptions, Root } from "./renderer.js"

export {
  createComponent,
  createElement,
  createTextNode,
  effect,
  insert,
  insertNode,
  memo,
  mergeProps,
  setProp,
  spread,
  use,
} from "./reconciler.js"
export type { RatatuixNode, SolidRoot } from "./reconciler.js"

export {
  onResize,
  useKeyboard,
  usePaste,
  useRenderer,
  useTerminalDimensions,
} from "./hooks.js"
export type { KeyboardOptions } from "./hooks.js"

export {
  createTestRoot,
  SolidTestRenderer,
  TestLocator,
  testRender,
} from "./testing.js"
export type {
  SolidTestRoot,
  TestElement,
  TestRenderOptions,
} from "./testing.js"

export type {
  DivProps,
  EventHandler,
  Props,
  PublicInstance,
  RatatuixEvent,
  TextProps,
} from "./types.js"
export type {
  BorderStyle,
  DimensionValue,
  NativeRenderer,
  Overflow,
  StyleDesc,
  TextAlign,
  WhiteSpace,
} from "@ratatuix/native/runtime"
export type {
  EventModifiers,
  EventPayload,
  RendererStats,
  TerminalOptions,
  TerminalSize,
} from "@ratatuix/native"


export type { JSX } from "./jsx-runtime.js"
