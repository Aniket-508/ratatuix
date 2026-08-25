import type { RendererStats, TerminalSize } from "./index.js"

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
export type HostElementType = "div" | "text"

/** CSS-like style interpreted in terminal cells. */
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

export type NativeValue = string | object | number | boolean | null

/** Exact mutation/query surface implemented by production and test renderers. */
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
  setCustomProp(id: number, key: string, value: NativeValue): void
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

export interface RatatuixEventLike {
  elementId: number
  eventType: string
}

export class EventRegistry<Event extends RatatuixEventLike> {
  dispatch(event: Event): void
  register(elementId: number, eventType: string, handler: (event: Event) => void): void
  unregister(elementId: number, eventType: string): void
  unregisterElement(elementId: number): void
  clearElements(): void
  subscribe(eventType: string, handler: (event: Event) => void): () => void
}

export interface BatchingOptions {
  onDestroyed?(elementId: number): void
}

export type MutationTuple = (number | string | boolean | object | null)[]

export function wrapWithBatching(
  inner: NativeRenderer,
  options?: BatchingOptions,
): NativeRenderer

export function installProcessCleanup(renderer: Pick<NativeRenderer, "shutdown">): () => void
