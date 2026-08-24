import { useState } from "react"
import { render, shutdown } from "@ratatuix/react"

function Counter() {
  const [count, setCount] = useState(0)
  const [hovered, setHovered] = useState(false)

  return (
    <div
      style={{
        width: 52,
        height: 13,
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        gap: 1,
        padding: 1,
        borderStyle: "rounded",
        borderColor: "cyan",
        title: " ratatuix counter ",
        backgroundColor: "ansi(235)",
        color: "white",
      }}
    >
      <text
        testId="count"
        tabIndex={0}
        style={{ width: "100%", textAlign: "center", bold: true, color: "lightCyan" }}
        onClick={() => setCount((current) => current + 1)}
      >
        Count: {count}
      </text>

      <text style={{ color: "darkGray" }}>Click a control, or use Tab + Enter</text>

      <div style={{ flexDirection: "row", gap: 3 }}>
        <text
          testId="decrement"
          tabIndex={0}
          style={{
            width: 12,
            textAlign: "center",
            bold: true,
            color: count > 0 ? "lightRed" : "darkGray",
            borderStyle: "plain",
          }}
          onClick={() => setCount((current) => Math.max(0, current - 1))}
          onKeyDown={(event) => {
            if (event.key === "enter") setCount((current) => Math.max(0, current - 1))
          }}
        >
          − decrement
        </text>

        <text
          testId="increment"
          tabIndex={0}
          style={{
            width: 12,
            textAlign: "center",
            bold: true,
            color: hovered ? "lightCyan" : "lightGreen",
            borderStyle: "plain",
          }}
          onClick={() => setCount((current) => current + 1)}
          onKeyDown={(event) => {
            if (event.key === "enter") setCount((current) => current + 1)
          }}
          onMouseEnter={() => setHovered(true)}
          onMouseLeave={() => setHovered(false)}
        >
          + increment
        </text>
      </div>

      <text
        testId="reset"
        tabIndex={0}
        style={{ width: 12, textAlign: "center", borderStyle: "plain", color: "yellow" }}
        onClick={() => setCount(0)}
        onKeyDown={(event) => {
          if (event.key === "enter") setCount(0)
        }}
      >
        reset
      </text>
      <text style={{ color: "darkGray", dim: true }}>q quit · Ctrl+C always restores the shell</text>
    </div>
  )
}

function App() {
  return (
    <div
      tabIndex={0}
      autoFocus
      onKeyDown={(event) => {
        if (
          event.key === "q" ||
          event.key === "escape" ||
          (event.key === "c" && event.modifiers?.ctrl)
        ) {
          shutdown()
          process.exit(0)
        }
      }}
      style={{
        width: "100%",
        height: "100%",
        alignItems: "center",
        justifyContent: "center",
        backgroundColor: "ansi(233)",
      }}
    >
      <Counter />
    </div>
  )
}

render(<App />, { title: "ratatuix counter" })
