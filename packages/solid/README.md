# @ratatuix/solid

SolidJS bindings for [ratatuix](https://github.com/tarkaworks/ratatuix).

The adapter uses Solid's universal renderer contract: compiled JSX calls fine-grained host operations, which become atomic mutation batches across the same napi-rs retained tree used by `@ratatuix/react`.

## Install

```bash
bun add @ratatuix/solid solid-js
```

## Bun setup

Solid JSX needs the universal compiler transform. Add the Ratatuix preload:

```toml
# bunfig.toml
preload = ["@ratatuix/solid/preload"]
```

For Bun tests, add the test preload too:

```toml
[test]
preload = ["@ratatuix/solid/preload"]
```

Configure JSX types:

```json
{
  "compilerOptions": {
    "jsx": "preserve",
    "jsxImportSource": "@ratatuix/solid"
  }
}
```

## Usage

```tsx
import { createSignal } from "solid-js"
import { render, shutdown, useKeyboard } from "@ratatuix/solid"

function App() {
  const [count, setCount] = createSignal(0)

  useKeyboard((event) => {
    if (event.key === "q") shutdown()
  })

  return (
    <div style={{ width: "100%", height: "100%", alignItems: "center" }}>
      <text
        tabIndex={0}
        autoFocus
        onClick={() => setCount((value) => value + 1)}
        style={{ color: "lightMagenta", bold: true }}
      >
        Count: {count()}
      </text>
    </div>
  )
}

render(() => <App />, { title: "Ratatuix Solid" })
```

Run with Bun:

```bash
bun app.tsx
```

## Vite

Use the Solid plugin's universal generation mode:

```ts
import { defineConfig } from "vite"
import solid from "vite-plugin-solid"

export default defineConfig({
  plugins: [
    solid({
      solid: {
        moduleName: "@ratatuix/solid",
        generate: "universal",
      },
    }),
  ],
})
```

## API

- `render(() => <App />, options)` mounts a production TTY root.
- `createRenderer()` creates the native renderer without initializing it.
- `createRoot(renderer, () => <App />)` mounts against an injected renderer.
- `shutdown()` disposes Solid and restores the terminal.
- `testRender(() => <App />, { width, height })` mounts against ratatui `TestBackend`.
- `useRenderer()` returns the native mutation/query interface.
- `useTerminalDimensions()` returns a reactive terminal-size accessor.
- `onResize(handler)` subscribes for the component lifetime.
- `useKeyboard(handler)` and `usePaste(handler)` attach root input handlers.

Solid control-flow components and reactive primitives continue to come from `solid-js`.

## Host elements

The JSX namespace exposes the same hosts and styles as the React adapter:

- `<div>`: layout, background, borders, clipping, scrolling, focus, and events.
- `<text>`: grapheme-safe terminal text.

Both use `style={{ ... }}` with Taffy cell-unit layout and terminal-native visual attributes.

## Testing

```tsx
import { createSignal } from "solid-js"
import { expect, test } from "bun:test"
import { testRender } from "@ratatuix/solid"

test("updates a signal", () => {
  const [count, setCount] = createSignal(0)
  const app = testRender(() => <text>Count: {count()}</text>, {
    width: 16,
    height: 2,
  })

  setCount(1)
  app.flush()

  expect(app.renderer.getScreenText()).toContain("Count: 1")
  app.dispose()
})
```

The test harness exposes exact cell lines, retained text/tree data, bounds, native click/key simulation, focus, scrolling, resizing, and draw counts.

See the [main README](https://github.com/tarkaworks/ratatuix#readme), [architecture guide](https://github.com/tarkaworks/ratatuix/blob/main/docs/content/docs/core-concepts/architecture.mdx), and [testing guide](https://github.com/tarkaworks/ratatuix/blob/main/docs/content/docs/testing/index.mdx).
