import type { JSX as SolidJSX } from "solid-js"

import { createComponent, createElement, spread } from "./reconciler.js"
import type { DivProps, TextProps } from "./types.js"

type SolidComponent = (props: Record<string, unknown>) => unknown

interface JsxProps {
  children?: unknown
  key?: unknown
  [key: string]: unknown
}

function normalizeProps(props: JsxProps | null | undefined): Record<string, unknown> {
  if (!props) return {}
  if (!("key" in props)) return props
  const { key: _key, ...rest } = props
  return rest
}

function createIntrinsicElement(type: string, props: Record<string, unknown>): unknown {
  const element = createElement(type)
  spread(element, props)
  return element
}

export function jsx(
  type: string | SolidComponent,
  props: JsxProps | null = {},
): unknown {
  const normalized = normalizeProps(props)
  return typeof type === "function"
    ? createComponent(type as (props: Record<string, unknown>) => never, normalized)
    : createIntrinsicElement(type, normalized)
}

export const jsxs = jsx
export const jsxDEV = jsx

export function Fragment(props: { children?: unknown }): unknown {
  return props.children ?? null
}

export namespace JSX {
  export type Element = SolidJSX.Element

  export interface IntrinsicElements {
    div: DivProps
    text: TextProps
  }

  export interface ElementChildrenAttribute {
    children: {}
  }
}
