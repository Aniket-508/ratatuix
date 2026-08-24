import type * as React from "react"
import type { DivProps, TextProps } from "./dist/types/host.js"

export { Fragment, jsxDEV } from "react/jsx-dev-runtime"
export { jsxDEV as jsx, jsxDEV as jsxs } from "react/jsx-dev-runtime"

export namespace JSX {
  type Element = React.JSX.Element
  interface ElementClass extends React.JSX.ElementClass {}
  interface ElementAttributesProperty extends React.JSX.ElementAttributesProperty {}
  interface ElementChildrenAttribute extends React.JSX.ElementChildrenAttribute {}
  type LibraryManagedAttributes<C, P> = React.JSX.LibraryManagedAttributes<C, P>
  interface IntrinsicAttributes extends React.JSX.IntrinsicAttributes {}
  interface IntrinsicClassAttributes<T> extends React.JSX.IntrinsicClassAttributes<T> {}
  interface IntrinsicElements {
    div: DivProps
    text: TextProps
  }
}
