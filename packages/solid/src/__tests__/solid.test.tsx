import { describe, expect, test } from "bun:test"
import { createEffect, createSignal, For } from "solid-js"
import { testRender, useKeyboard } from "@ratatuix/solid"

describe("Ratatuix Solid renderer", () => {
  test("renders Solid JSX into TestBackend cells", () => {
    const app = testRender(
      () => (
        <div
          style={{
            width: "100%",
            height: "100%",
            borderStyle: "rounded",
            title: "Solid",
            flexDirection: "column",
          }}
        >
          <text testId="message">Hello Solid</text>
        </div>
      ),
      { width: 20, height: 4 },
    )

    expect(app.renderer.getScreenLines()).toEqual([
      "╭Solid─────────────╮",
      "│Hello Solid       │",
      "│                  │",
      "╰──────────────────╯",
    ])
    expect(app.renderer.getByTestId("message").element().type).toBe("text")
    app.dispose()
  })

  test("updates only dynamic text when a signal changes", async () => {
    const seen: number[] = []
    const [count, setCount] = createSignal(0)
    createEffect(() => seen.push(count()))
    const app = testRender(
      () => <text>Count: {count()}</text>,
      { width: 16, height: 2 },
    )
    const before = app.renderer.getDrawCount()

    setCount((current) => current + 1)
    app.flush()
    expect(seen).toEqual([0, 1])

    expect(app.renderer.getAllText()).toEqual(["Count: ", "1"])
    expect(app.renderer.getScreenText()).toContain("Count: 1")
    expect(app.renderer.getDrawCount()).toBe(before + 1)
    app.dispose()
  })

  test("dispatches native clicks into Solid signal handlers", () => {
    const app = testRender(
      () => {
        const [count, setCount] = createSignal(0)
        return (
          <div style={{ flexDirection: "column" }}>
            <text>Count: {count()}</text>
            <text testId="increment" onClick={() => setCount((value) => value + 1)}>
              increment
            </text>
          </div>
        )
      },
      { width: 20, height: 4 },
    )

    app.renderer.getByTestId("increment").click()

    expect(app.renderer.getScreenText()).toContain("Count: 1")
    app.dispose()
  })

  test("reconciles keyed For collections without rebuilding the whole tree", () => {
    let reverse = () => {}
    const app = testRender(
      () => {
        const [items, setItems] = createSignal(["one", "two", "three"])
        reverse = () => setItems((current) => [...current].reverse())
        return (
          <div style={{ flexDirection: "column" }}>
            <For each={items()}>{(item) => <text testId={item}>{item}</text>}</For>
          </div>
        )
      },
      { width: 12, height: 4 },
    )

    reverse()
    app.flush()

    expect(app.renderer.getAllText()).toEqual(["three", "two", "one"])
    expect(app.renderer.getScreenLines().slice(0, 3)).toEqual([
      "three       ",
      "two         ",
      "one         ",
    ])
    app.dispose()
  })

  test("useKeyboard receives bubbled keys after focused element handlers", () => {
    const seen: string[] = []
    const app = testRender(
      () => {
        useKeyboard(() => seen.push("hook"))
        return (
          <text
            testId="focused"
            tabIndex={0}
            autoFocus
            onKeyDown={() => seen.push("element")}
          >
            focused
          </text>
        )
      },
      { width: 12, height: 2 },
    )

    app.renderer.simulateKey("q")

    expect(seen).toEqual(["element", "hook"])
    app.dispose()
  })

  test("an unchanged retained revision does not draw", () => {
    const app = testRender(() => <text>steady</text>, { width: 12, height: 2 })
    const before = app.renderer.getDrawCount()

    expect(app.flush()).toBe(false)
    expect(app.flush()).toBe(false)
    expect(app.renderer.getDrawCount()).toBe(before)
    app.dispose()
  })
})
