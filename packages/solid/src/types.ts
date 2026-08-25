import type { EventPayload } from "@ratatuix/native"
import type { HostElementType, StyleDesc } from "@ratatuix/native/runtime"
import type { JSX as SolidJSX } from "solid-js"

export type {
  BorderStyle,
  DimensionValue,
  NativeRenderer,
  Overflow,
  StyleDesc,
  TextAlign,
  WhiteSpace,
} from "@ratatuix/native/runtime"
export type { EventPayload, RendererStats, TerminalOptions, TerminalSize } from "@ratatuix/native"

export type RatatuixEvent = EventPayload
export type EventHandler = (event: RatatuixEvent) => void

export interface PublicInstance {
  readonly id: number
  readonly type: HostElementType
}

export interface Props {
  style?: StyleDesc
  children?: SolidJSX.Element
  ref?: (instance: PublicInstance) => void
  testId?: string
  autoFocus?: boolean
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
