import { expect, test } from "bun:test"
import { TestRatatuixRenderer } from "@ratatuix/native"
import { createSignal } from "solid-js/dist/solid.js"
import { createElement, createRoot, insert } from "@ratatuix/solid"

test("manual universal insertion reacts", () => {
  const native = new TestRatatuixRenderer(12, 2)
  let setValue = (_value: number) => {}
  const root = createRoot(native, () => {
    const [value, set] = createSignal(0)
    setValue = set
    const node = createElement("text")
    insert(node, value)
    return node
  })
  native.flush()
  setValue(1)
  root.flush()
  native.flush()
  expect(native.getAllText()).toEqual(["1"])
  root.dispose()
})
