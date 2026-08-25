# ratatuix

React and SolidJS bindings for [ratatui](https://github.com/ratatui/ratatui).

Ratatuix renders reactive component trees directly into a terminal through a native Rust renderer. There is no DOM, browser, Electron process, web view, or serialized application tree. React's reconciler and Solid's universal renderer send fine-grained mutations over the same napi-rs bridge; Rust retains the element tree, lays it out with Taffy, and paints it with ratatui.

The architecture follows [remorses/gpuix](https://github.com/remorses/gpuix), adapted for a terminal rather than a GPU window.

```text
React state / Solid signal update
              │
              ▼
framework adapter mutation commit
              │  createElement / setText / setStyle / appendChild / …
              ▼
@napi-rs: one atomic applyBatch call per commit
              │
              ▼
Rust RetainedTree ── Taffy layout ── ratatui Buffer
                                           │
                                           ▼ previous-buffer diff
                                    changed terminal cells only
```

## Status

Ratatuix currently provides the core renderer:

- `<div>` and `<text>` host elements;
- Taffy flex, block, and grid layout in terminal-cell units;
- ANSI, indexed, truecolor, and CSS colors;
- line-drawing borders and terminal text attributes;
- mouse, keyboard, focus, resize, paste, and scroll events;
- clipped and persistent native scrolling;
- hot remounts for both framework adapters;
- headless ratatui `TestBackend` harnesses for React and SolidJS.

The first published release is tracked by [Tegami](https://tegami.fuma-nama.dev/) in [`.tegami/initial-release.md`](.tegami/initial-release.md).

## Requirements

- Node.js 18 or newer for applications;
- a supported prebuilt native package:
  - macOS arm64 or x64;
  - Linux glibc arm64 or x64;
  - Windows arm64 or x64;
- a real TTY for production rendering.

Repository release tooling uses Node.js 24 and Bun 1.4.

## Install

### React

```bash
bun add @ratatuix/react react
```

Configure TypeScript's automatic JSX runtime:

```json
{
  "compilerOptions": {
    "jsx": "react-jsx",
    "jsxImportSource": "@ratatuix/react"
  }
}
```

### SolidJS

```bash
bun add @ratatuix/solid solid-js
```

Solid uses universal JSX compilation. Add `@ratatuix/solid/preload` to `bunfig.toml` and use `\"jsx\": \"preserve\"`; see [`packages/solid/README.md`](packages/solid/README.md) for Bun and Vite setup.

Both adapters install `@ratatuix/native` and the platform-specific native package transitively.

## React quickstart

```tsx
import { useState } from "react"
import { render, shutdown } from "@ratatuix/react"

function App() {
  const [count, setCount] = useState(0)

  return (
    <div
      tabIndex={0}
      autoFocus
      onKeyDown={(event) => {
        if (event.key === "q" || event.key === "escape") shutdown()
      }}
      style={{
        width: "100%",
        height: "100%",
        alignItems: "center",
        justifyContent: "center",
        backgroundColor: "ansi(233)",
      }}
    >
      <div
        style={{
          width: 36,
          height: 9,
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          gap: 1,
          borderStyle: "rounded",
          borderColor: "cyan",
          title: " Counter ",
        }}
      >
        <text style={{ bold: true, color: "lightCyan" }}>Count: {count}</text>
        <text
          tabIndex={0}
          onClick={() => setCount((current) => current + 1)}
          onKeyDown={(event) => {
            if (event.key === "enter") setCount((current) => current + 1)
          }}
          style={{ width: 14, textAlign: "center", borderStyle: "plain" }}
        >
          increment
        </text>
        <text style={{ dim: true }}>Tab + Enter · q quits</text>
      </div>
    </div>
  )
}

render(<App />, { title: "ratatuix counter" })
```

Run it with Bun:

```bash
bun app.tsx
```

A larger working version lives in [`examples/counter.tsx`](examples/counter.tsx):

```bash
bun run example:counter
```

## SolidJS quickstart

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

For Bun, preload the compiler:

```toml
preload = ["@ratatuix/solid/preload"]
```

Run the complete example:

```bash
bun run example:solid
```

## Host elements

### `<div>`

A layout and paint container. It can own backgrounds, borders, clipping, scrolling, focus, and event listeners.

### `<text>`

Terminal text with grapheme-safe wrapping and Unicode cell-width measurement. Raw strings become retained text nodes, so React text updates use the fine-grained `setText` mutation.

```tsx
<text style={{ color: "#89b4fa", bold: true, underline: true }}>
  Hello, terminal
</text>
```

## Styling

Numbers are terminal cells, not pixels. Percentages use strings such as `"100%"`.

```tsx
<div
  style={{
    flexDirection: "column",
    width: 40,
    minHeight: 8,
    padding: 1,
    gap: 1,
    borderStyle: "double",
    borderColor: "ansi(45)",
    backgroundColor: "oklch(18% 0.02 260)",
  }}
/>
```

Supported groups:

- **Layout:** `display`, `flexDirection`, `flexWrap`, `flexGrow`, `flexShrink`, `flexBasis`, `alignItems`, `alignSelf`, `alignContent`, `justifyContent`, `gap`, `rowGap`, `columnGap`.
- **Sizing:** `width`, `height`, `minWidth`, `minHeight`, `maxWidth`, `maxHeight`.
- **Spacing:** `padding*`, `margin*`.
- **Position:** `position`, `top`, `right`, `bottom`, `left`.
- **Overflow:** `overflow`, `overflowX`, `overflowY`; `"scroll"` persists and clamps offsets.
- **Color:** `color`, `backgroundColor`, `borderColor`, `underlineColor`.
- **Border:** `borderStyle`, `title`.
- **Text:** `bold`, `dim`, `italic`, `underline`, `reverse`, `strikethrough`, `blink`, `textAlign`, `whiteSpace`, `lineClamp`.
- **Hit testing:** `pointerEvents`.

Border styles are `"plain"`, `"rounded"`, `"double"`, `"thick"`, `"quadrantInside"`, and `"quadrantOutside"`.

Colors accept:

- terminal palette names such as `"cyan"`, `"lightCyan"`, and `"darkGray"`;
- xterm-256 indexes such as `"ansi(240)"`;
- hex and CSS color functions such as `#89b4fa`, `rgb()`, `hsl()`, and `oklch()`.

Palette names remain theme-controlled. Explicit CSS colors resolve to truecolor RGB.

## Events and focus

```tsx
<text
  tabIndex={0}
  autoFocus
  onClick={(event) => console.log(event.x, event.y)}
  onKeyDown={(event) => {
    if (event.key === "enter") submit()
  }}
>
  Submit
</text>
```

Supported props:

- `onClick`, `onMouseDown`, `onMouseUp`, `onMouseEnter`, `onMouseLeave`, `onMouseMove`;
- `onKeyDown`, `onKeyUp`, `onPaste`;
- `onFocus`, `onBlur`;
- `onScroll`.

Events originate from native crossterm input, hit-test against the last painted layout, and bubble from the target toward retained ancestors. Rust stores only listener flags; JavaScript closures stay in the event registry.

`tabIndex={0}` joins normal Tab order. Positive values sort first. `tabIndex={-1}` remains programmatically/click focusable but is skipped by Tab. `autoFocus` focuses the first eligible mounted element.

## Redraw model

Ratatuix has no JavaScript frame loop.

The terminal thread blocks until a mutation, native scroll, or resize arrives. A retained revision advances only when visible state changes. Re-sending identical styles or text does not draw. Multiple commits waiting on the terminal thread coalesce into one frame.

Each real draw defines the complete ratatui frame. Ratatui then compares it with its previous buffer and writes only changed cells. This gives both levels of filtering:

1. no frame when application state did not change;
2. no terminal write for cells that stayed equal inside a changed frame.

See [the architecture guide](docs/content/docs/core-concepts/architecture.mdx) for the full protocol and threading model.

## Testing

The test renderer uses ratatui's real `TestBackend` and the same retained tree, layout, painter, hit testing, and React reconciler as production.

```tsx
import { expect, test } from "vitest"
import { createTestRoot } from "@ratatuix/react/testing"

function Greeting() {
  return <text testId="greeting">hello</text>
}

test("renders terminal cells", () => {
  const app = createTestRoot({ width: 12, height: 2 })
  app.render(<Greeting />)

  expect(app.renderer.getScreenLines()).toEqual([
    "hello       ",
    "            ",
  ])
  expect(app.renderer.getByTestId("greeting").element().type).toBe("text")
})
```

The harness can inspect terminal lines, retained JSON, painted text, bounds, draw counts, focus, and scroll offsets. It can simulate native clicks and keys without a PTY.

See [the testing guide](docs/content/docs/testing/index.mdx).

## Packages

- [`@ratatuix/native`](packages/native): Rust/napi-rs renderer and platform binaries.
- [`@ratatuix/react`](packages/react): React reconciler, JSX types, hooks, and testing API.
- [`@ratatuix/solid`](packages/solid): Solid universal renderer, compiler plugin, hooks, and testing API.

## Development

```bash
bun install
bun run build:native:debug
bun run test
bun run example:react
bun run example:solid
bun run dev:docs
```

Run the complete local gate:

```bash
bun run check
```

[Turborepo](https://turborepo.dev) orchestrates every task over Bun
workspaces, so `bun run test` builds the native addon first on its own and
replays unchanged work from cache. A warm `bun run check` reports
`FULL TURBO`.

Native `.node` modules cannot be unloaded from a live Node/Bun process. Rebuild native code, then restart the application or test process. Adapter-only edits can remount against the same native terminal host.

See [the contributing guide](docs/content/docs/contributing/index.mdx) for build, CI, and release details.

## Release process

Tegami keeps `@ratatuix/native`, `@ratatuix/react`, and `@ratatuix/solid` in one synchronized release group.

```bash
bun run tegami              # create a changelog fragment
bun run tegami pr preview   # preview pending bumps
```

On `main`, GitHub Actions opens a **Version Packages** pull request. Merging it publishes all six napi-rs platform packages, the native root package, and both framework adapters through npm trusted publishing.

## License

[Apache License 2.0](LICENSE). The vendored Solid universal reconciler remains under its original MIT terms; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
