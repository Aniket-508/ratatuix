import type * as React from "react"
import type {
  EventPayload,
  RatatuixRenderer,
  RendererStats,
  TerminalOptions,
  TerminalSize,
  TestRatatuixRenderer,
} from "@ratatuix/native"
import type {
  HostElementType,
  NativeRenderer,
  StyleDesc,
} from "@ratatuix/native/runtime"

export type { EventPayload, RendererStats, TerminalOptions, TerminalSize }
export type {
  BorderStyle,
  DimensionValue,
  NativeRenderer,
  Overflow,
  StyleDesc,
  TextAlign,
  WhiteSpace,
} from "@ratatuix/native/runtime"
export type NativeRatatuixRenderer = RatatuixRenderer
export type NativeTestRatatuixRenderer = TestRatatuixRenderer

export interface RatatuixEvent extends EventPayload {}
export type EventHandler = (event: RatatuixEvent) => void

/** Props shared by every React host element. */
export interface Props {
  style?: StyleDesc
  children?: React.ReactNode
  ref?: React.Ref<PublicInstance>
  testId?: string
  autoFocus?: boolean
  /** `0` joins Tab order; `-1` is focusable only through click/ref. */
  tabIndex?: number

  onClick?: EventHandler
  onMouseDown?: EventHandler
  onMouseUp?: EventHandler
  onMouseEnter?: EventHandler
  onMouseLeave?: EventHandler
  onMouseMove?: EventHandler
  onKeyDown?: EventHandler
  onKeyUp?: EventHandler
  onFocus?: EventHandler
  onBlur?: EventHandler
  onScroll?: EventHandler
  onPaste?: EventHandler
}

export interface DivProps extends Props {}
export interface TextProps extends Props {}

export type ElementType = HostElementType

export interface Container {
  renderer: NativeRenderer
}

/** Thin JS handle exposed through refs. Real state stays in Rust. */
export interface Instance {
  id: number
  type: ElementType
  props: Props
}

export interface TextInstance {
  id: number
  text: string
}

export type PublicInstance = Instance

export interface HostContext {
  isInsideText: boolean
}
