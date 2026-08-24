# Testing

Ratatuix tests behavior at three layers:

1. Rust unit tests for retained mutations, layout, Unicode wrapping, paint, colors, scrolling, and native event state.
2. React/Vitest and Solid/Bun tests against the native `TestRatatuixRenderer` and ratatui `TestBackend`.
3. PTY smoke tests for real alternate-screen lifecycle and crossterm input.

## Run tests

```bash
bun run test
```

This runs native Cargo tests, React Vitest tests, and compiler-transformed Solid Bun tests.

The complete local gate adds formatting, Clippy, package builds, example type checking, and documentation links:

```bash
bun run check
```

Individual commands:

```bash
bun run test:native
bun run test:react
bun run test:solid
bun run lint:native
bun run typecheck:examples
bun run check:docs
```

Framework-adapter tests need a native binding for the current platform. Build it first after a Rust change:

```bash
bun run build:native:debug
bun run test:react
bun run test:solid
```

## React TestBackend harness

Create a test root from either the main package or the testing entry point:

```tsx
import { createTestRoot } from "@ratatuix/react/testing"

const app = createTestRoot({ width: 30, height: 6 })
app.render(
  <div style={{ borderStyle: "rounded", title: "Test" }}>
    <text testId="message">hello</text>
  </div>,
)
```

`createTestRoot()` mounts a real concurrent React root against `TestRenderer`. The renderer delegates mutations to the native test class, flushes React events synchronously, and draws through ratatui's `TestBackend`.

There is no JavaScript shadow tree. Queries parse native retained-tree JSON.

## Solid TestBackend harness

Solid follows the OpenTUI-style `testRender(() => <App />)` shape:

```tsx
import { createSignal } from "solid-js"
import { testRender } from "@ratatuix/solid"

const [count, setCount] = createSignal(0)
const app = testRender(
  () => <text testId="count">Count: {count()}</text>,
  { width: 20, height: 3 },
)

setCount(1)
app.flush()
```

The Bun test preload runs `babel-preset-solid` in universal mode, so signal changes call `replaceText`, keyed `<For>` updates call the universal array reconciler, and host operations enter the same native mutation batches as React.

`testRender()` returns `{ root, renderer, flush, dispose }`. `SolidTestRenderer` exposes the same cell/tree/bounds/input queries used below.

## Cell assertions

`getScreenLines()` returns fixed-width terminal rows, including trailing spaces:

```tsx
expect(app.renderer.getScreenLines()).toEqual([
  "╭Test────────────────────────╮",
  "│hello                       │",
  "│                            │",
  "│                            │",
  "│                            │",
  "╰────────────────────────────╯",
])
```

`getScreenText()` joins those rows with newlines.

Prefer cell assertions for visible behavior. They cover layout, clipping, border glyphs, text wrapping, paint order, and Unicode cell widths together.

## Retained and painted text

```tsx
app.renderer.getAllText()      // raw retained text nodes, document order
app.renderer.getPaintedText()  // strings visible in the last paint
```

`getAllText()` is useful when layout is irrelevant. `getPaintedText()` distinguishes retained offscreen/clipped content from actual output.

## Tree and bounds

```tsx
const tree = app.renderer.getTree()
const rootId = app.renderer.getRootId()
const bounds = app.renderer.getElementBounds(rootId!)
```

The JSON tree includes:

- element type and numeric ID;
- `testId` and own text;
- last painted bounds;
- listener flags;
- custom props;
- ordered children.

Bounds are `[x, y, width, height]` in terminal cells.

## Locators

Locators require exactly one match:

```tsx
const save = app.renderer.getByTestId("save")
const label = app.renderer.getByText("Save")
const text = app.renderer.getByType("text")

expect(save.element().type).toBe("text")
```

Ambiguous or missing locators throw with the match count. Queries operate on the latest native tree.

## Native input simulation

`click()` uses the center of the element's last painted bounds and goes through native hit testing:

```tsx
app.renderer.getByTestId("increment").click()
```

The path is the same as production after crossterm has supplied coordinates:

```text
coordinates → PaintSnapshot hit test → retained listener flags
            → EventPayload → JS registry → framework update → native mutations
```

Keyboard input focuses the located element before dispatch:

```tsx
app.renderer.getByTestId("submit").press("enter")
```

Lower-level methods are also available:

```tsx
app.renderer.simulateClick(10, 3)
app.renderer.focusElement(elementId)
app.renderer.simulateKey("q")
```

Events drain synchronously. Each payload runs inside `flushSync`, so assertions can follow the input call without sleeps or polling.

## Focus and bubbling tests

Key and mouse payloads bubble from the native target toward listening ancestors. Test both the order and state transition when behavior depends on it:

```tsx
const seen: string[] = []
app.render(
  <div onKeyDown={() => seen.push("parent")}>
    <text
      testId="child"
      tabIndex={0}
      autoFocus
      onKeyDown={() => seen.push("child")}
    >
      child
    </text>
  </div>,
)

app.renderer.simulateKey("q")
expect(seen).toEqual(["child", "parent"])
```

## Redraw tests

The test renderer exposes the native draw count and whether `flush()` drew:

```tsx
const before = app.renderer.getDrawCount()
expect(app.renderer.flush()).toBe(false)
expect(app.renderer.flush()).toBe(false)
expect(app.renderer.getDrawCount()).toBe(before)
```

This defends the terminal-specific invariant: no retained revision change means no ratatui frame.

When testing a reactive update, one flushed React commit or Solid signal update should cause one additional native draw:

```tsx
const before = app.renderer.getDrawCount()
app.renderer.getByTestId("increment").click()
expect(app.renderer.getDrawCount()).toBe(before + 1)
```

## Scrolling tests

Use `scrollTo()` and inspect the clamped native offset:

```tsx
app.renderer.scrollTo(scrollerId, 0, 999)
app.renderer.flush()
expect(app.renderer.getScrollOffset(scrollerId)).toEqual([0, maxScroll])
```

Assert the resulting cell rows to cover clipping and paint offsets.

## Resizing

```tsx
app.renderer.resize(100, 30)
expect(app.renderer.getWindowSize()).toEqual({ width: 100, height: 30 })
```

Resize forces a frame even when retained content is unchanged because the layout constraint changed.

## Native unit tests

Rust tests live alongside their modules, rooted at [`packages/native/src/lib.rs`](../packages/native/src/lib.rs):

- `batch.rs`: atomic parsing and JavaScript-safe IDs;
- `retained_tree.rs`: DOM-like mutation invariants and revisions;
- `layout.rs`: Taffy cell layout and text measurement;
- `text.rs`: graphemes, widths, wrapping, clipping, ellipsis;
- `paint.rs`: terminal glyphs, hit order, pointer pass-through;
- `test_renderer.rs`: actual TestBackend cells, redraw suppression, input, scroll clamping;
- `color.rs` and `style.rs`: terminal/CSS parsing and style semantics.

New tests should defend observable contracts or mutation invariants, not source structure.

## Real PTY smoke test

TestBackend cannot prove raw-mode restoration or crossterm's actual input path. Before a release, run both adapters:

```bash
bun run example:react
bun run example:solid
```

Verify:

1. the alternate-screen counter appears;
2. Tab changes focus;
3. Enter increments the counter;
4. mouse click and hover work when mouse capture is supported;
5. q, Escape, and Ctrl+C exit;
6. the normal shell screen, cursor, and line discipline return.

CI additionally loads the built native addon under Node on macOS arm64, Linux x64, and Windows x64.
