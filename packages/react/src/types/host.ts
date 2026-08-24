import type * as React from "react"
import type {
  EventPayload,
  RatatuixRenderer,
  RendererStats,
  TerminalOptions,
  TerminalSize,
  TestRatatuixRenderer,
} from "@ratatuix/native"

export type { EventPayload, RendererStats, TerminalOptions, TerminalSize }
export type NativeRatatuixRenderer = RatatuixRenderer
export type NativeTestRatatuixRenderer = TestRatatuixRenderer

/** A number is terminal cells; percentages are strings like `"100%"`. */
export type DimensionValue = number | `${number}%` | "auto"

export type BorderStyle =
  | "none"
  | "plain"
  | "rounded"
  | "double"
  | "thick"
  | "quadrantInside"
  | "quadrantOutside"

export type Overflow = "visible" | "hidden" | "scroll" | "clip"
export type TextAlign = "left" | "center" | "right"
export type WhiteSpace = "normal" | "nowrap" | "pre"

/**
 * CSS-like style, interpreted in terminal cells.
 *
 * Layout maps directly onto Taffy (the same flexbox engine GPUI uses).
 * Visual properties are terminal-native: line-drawing borders and text
 * attributes replace GPU-only radius, shadows, opacity, fonts, and cursors.
 */
export interface StyleDesc {
  display?: "flex" | "block" | "grid" | "none"
  visibility?: "visible" | "hidden"
  flexDirection?: "row" | "column" | "rowReverse" | "columnReverse"
  flexWrap?: "nowrap" | "wrap" | "wrapReverse"
  flexGrow?: number
  flexShrink?: number
  flexBasis?: DimensionValue
  alignItems?: "start" | "end" | "flexStart" | "flexEnd" | "center" | "baseline" | "stretch"
  alignSelf?: "start" | "end" | "flexStart" | "flexEnd" | "center" | "baseline" | "stretch"
  alignContent?:
    | "start"
    | "end"
    | "flexStart"
    | "flexEnd"
    | "center"
    | "stretch"
    | "spaceBetween"
    | "spaceAround"
    | "spaceEvenly"
  justifyContent?:
    | "start"
    | "end"
    | "flexStart"
    | "flexEnd"
    | "center"
    | "stretch"
    | "spaceBetween"
    | "spaceAround"
    | "spaceEvenly"

  gap?: number
  rowGap?: number
  columnGap?: number

  width?: DimensionValue
  height?: DimensionValue
  minWidth?: DimensionValue
  minHeight?: DimensionValue
  maxWidth?: DimensionValue
  maxHeight?: DimensionValue

  padding?: number
  paddingTop?: number
  paddingRight?: number
  paddingBottom?: number
  paddingLeft?: number
  margin?: number
  marginTop?: number
  marginRight?: number
  marginBottom?: number
  marginLeft?: number

  position?: "relative" | "absolute"
  top?: DimensionValue
  right?: DimensionValue
  bottom?: DimensionValue
  left?: DimensionValue

  overflow?: Overflow
  overflowX?: Overflow
  overflowY?: Overflow

  /** ANSI name (`"cyan"`), indexed palette (`"ansi(240)"`), or CSS color. */
  backgroundColor?: string
  /** Inherits into descendant text. */
  color?: string

  borderStyle?: BorderStyle
  borderColor?: string
  /** Text embedded in the top border line. */
  title?: string

  bold?: boolean
  dim?: boolean
  italic?: boolean
  underline?: boolean
  underlineColor?: string
  reverse?: boolean
  strikethrough?: boolean
  blink?: boolean

  textAlign?: TextAlign
  whiteSpace?: WhiteSpace
  lineClamp?: number
  pointerEvents?: "auto" | "none"
}

export interface RatatuixEvent extends EventPayload {}
export type EventHandler = (event: RatatuixEvent) => void

/** Props shared by every host element. */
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

export type ElementType = "div" | "text"

/** The exact JS-facing mutation bridge implemented by both native classes. */
export interface NativeRenderer {
  createElement(id: number, elementType: string): void
  destroyElement(id: number): number[]
  appendChild(parentId: number, childId: number): void
  removeChild(parentId: number, childId: number): void
  insertBefore(parentId: number, childId: number, beforeId: number): void
  setStyle(id: number, style: string | object): void
  setText(id: number, content: string): void
  setEventListener(id: number, eventType: string, hasHandler: boolean): void
  setRoot(id: number): void
  setCustomProp(
    id: number,
    key: string,
    value: string | object | number | boolean | null,
  ): void
  commitMutations(): void
  applyBatch?(json: string): number[]

  getWindowSize?(): TerminalSize
  focusElement?(elementId: number): void
  getFocusedElement?(): number | null
  scrollTo?(elementId: number, x: number, y: number): void
  getScrollOffset?(elementId: number): number[] | null
  getStats?(): RendererStats
  shutdown?(): void
}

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
