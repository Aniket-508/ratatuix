import { useState } from "react"
import type { ReactNode } from "react"
import { describe, expect, test } from "vitest"

import { createTestRoot } from "../testing.js"

function Counter(): ReactNode {
  const [count, setCount] = useState(0)
  return (
    <div
      style={{
        borderStyle: "rounded",
        title: "Counter",
        flexDirection: "column",
        padding: 1,
      }}
    >
      <text testId="count" style={{ color: "cyan", bold: true }}>
        Count: {count}
      </text>
      <text
        testId="increment"
        tabIndex={0}
        onClick={() => setCount((current) => current + 1)}
        onKeyDown={(event) => {
          if (event.key === "enter") setCount((current) => current + 1)
        }}
      >
        [ Increment ]
      </text>
    </div>
  )
}

describe("ratatuix React renderer", () => {
  test("mounts React into real terminal cells", () => {
    const root = createTestRoot({ width: 24, height: 8 })
    root.render(<Counter />)

    expect(root.renderer.getAllText()).toEqual(["Count: ", "0", "[ Increment ]"])
    expect(root.renderer.getScreenLines()).toEqual([
      "╭Counter───────────────╮",
      "│                      │",
      "│ Count: 0             │",
      "│ [ Increment ]        │",
      "│                      │",
      "│                      │",
      "│                      │",
      "╰──────────────────────╯",
    ])
    expect(root.renderer.getByTestId("count").element().type).toBe("text")
    root.unmount()
  })

  test("native hit testing dispatches click to the JS closure and reconciles text only", () => {
    const root = createTestRoot({ width: 24, height: 8 })
    root.render(<Counter />)
    const drawsBefore = root.renderer.getDrawCount()

    root.renderer.getByTestId("increment").click()

    expect(root.renderer.getAllText()).toEqual(["Count: ", "1", "[ Increment ]"])
    expect(root.renderer.getScreenText()).toContain("Count: 1")
    expect(root.renderer.getDrawCount()).toBe(drawsBefore + 1)
    root.unmount()
  })

  test("focus and key events use the native event path", () => {
    const root = createTestRoot({ width: 24, height: 8 })
    root.render(<Counter />)

    root.renderer.getByTestId("increment").press("enter")

    expect(root.renderer.getFocusedElement()).toBe(
      root.renderer.getByTestId("increment").element().id,
    )
    expect(root.renderer.getScreenText()).toContain("Count: 1")
    root.unmount()
  })

  test("key events bubble from the focused child to ancestor handlers", () => {
    const seen: string[] = []
    const root = createTestRoot({ width: 20, height: 3 })
    root.render(
      <div onKeyDown={() => seen.push("parent")}>
        <text
          testId="focused"
          tabIndex={0}
          autoFocus
          onKeyDown={() => seen.push("child")}
        >
          focused
        </text>
      </div>,
    )

    root.renderer.simulateKey("q")

    expect(seen).toEqual(["child", "parent"])
    expect(root.renderer.getFocusedElement()).toBe(
      root.renderer.getByTestId("focused").element().id,
    )
    root.unmount()
  })

  test("rendering the same element again preserves its registered closure", () => {
    let clicks = 0
    const node = (
      <text testId="stable" onClick={() => clicks++}>
        stable
      </text>
    )
    const root = createTestRoot({ width: 20, height: 3 })
    root.render(node)
    root.render(node)

    root.renderer.getByTestId("stable").click()

    expect(clicks).toBe(1)
    root.unmount()
  })

  test("no changed revision means no terminal draw", () => {
    const root = createTestRoot({ width: 24, height: 8 })
    root.render(<Counter />)
    const draws = root.renderer.getDrawCount()

    expect(root.renderer.flush()).toBe(false)
    expect(root.renderer.flush()).toBe(false)
    expect(root.renderer.getDrawCount()).toBe(draws)
    root.unmount()
  })

  test("unmount destroys the retained subtree and clears the frame", () => {
    const root = createTestRoot({ width: 12, height: 3 })
    root.render(<text>goodbye</text>)
    expect(root.renderer.getAllText()).toEqual(["goodbye"])

    root.unmount()

    expect(root.renderer.getAllText()).toEqual([])
    expect(root.renderer.getScreenLines()).toEqual(["            ", "            ", "            "])
  })
})
