# Architecture

Ratatuix has React and SolidJS adapters over one Rust terminal host. It follows gpuix's split between a JavaScript framework adapter and a native retained element tree while replacing GPU-window behavior with ratatui and crossterm. The Solid adapter additionally follows OpenTUI's universal-renderer/compiler pattern.

## Package boundary

```text
packages/react ── react-reconciler ──┐
                                     │
packages/solid ── Solid universal ───┼──► @ratatuix/native/runtime
                 JSX compiler        │          │
                                     │          ▼ napi
                                     └──► RatatuixRenderer
                                                │
                                                ├── RetainedTree
                                                ├── Taffy layout
                                                ├── ratatui Buffer
                                                └── crossterm input
```

Each framework package owns its component lifecycle and event closures. `@ratatuix/native/runtime` owns the shared batching contract, event-registry implementation, style types, and process cleanup. Rust never stores a React fiber, Solid owner, or JavaScript closure. It receives numeric element IDs, strings, style data, listener flags, and ordered child mutations.

## Mutation protocol

The native renderer exposes DOM-shaped operations:

```ts
interface NativeRenderer {
  createElement(id: number, elementType: string): void
  destroyElement(id: number): number[]
  appendChild(parentId: number, childId: number): void
  removeChild(parentId: number, childId: number): void
  insertBefore(parentId: number, childId: number, beforeId: number): void
  setStyle(id: number, style: string | object): void
  setText(id: number, content: string): void
  setEventListener(id: number, eventType: string, hasHandler: boolean): void
  setRoot(id: number): void
  setCustomProp(id: number, key: string, value: unknown): void
  commitMutations(): void
  applyBatch?(json: string): number[]
}
```

JavaScript allocates monotonically increasing numeric IDs. Rust converts them to `u64` after rejecting negative, fractional, non-finite, and JavaScript-unsafe values.

### One crossing per commit

Framework adapters call several host methods during one reactive update. `wrapWithBatching()` records each operation as a tuple:

```json
[
  ["createElement", 1, "div"],
  ["createElement", 2, "text"],
  ["setText", 2, "hello"],
  ["appendChild", 1, 2],
  ["setRoot", 1]
]
```

React flushes from `resetAfterCommit()`. Solid schedules one microtask commit and also exposes an explicit root flush for tests. In both cases the batching proxy serializes the tuple array once and invokes `applyBatch()` once. This is not a serialized UI tree: the payload remains a list of fine-grained mutations produced by the framework's own diff.

Rust parses and validates every tuple before changing the tree. If one operation is malformed, the complete batch fails and retained state stays unchanged. A successful batch acquires the tree lock once and returns IDs destroyed recursively so JavaScript can remove their event closures.

## React host instances

A JavaScript host instance is intentionally thin:

```ts
interface Instance {
  id: number
  type: "div" | "text"
  props: Props
}
```

The Rust `RetainedTree` owns content, style, children, parents, custom props, event flags, focus metadata, test IDs, and scroll offsets.

Raw framework strings always become native `text` nodes. Text changes therefore send `setText(id, value)` instead of replacing or serializing a parent subtree.

The important host callbacks are:

| React callback | Native mutation |
| --- | --- |
| `createInstance` | `createElement`, style, listener flags, universal props |
| `createTextInstance` | `createElement("text")`, `setText` |
| `appendInitialChild` / `appendChild` | `appendChild` |
| `insertBefore` | `insertBefore` |
| `commitUpdate` | full `setStyle`, changed listeners and props |
| `commitTextUpdate` | `setText` |
| `appendChildToContainer` | `setRoot` |
| `detachDeletedInstance` | recursive `destroyElement` |
| `resetAfterCommit` | flush the mutation batch |

The host re-sends a complete per-element style object during `commitUpdate`. Rust compares it to the retained style before advancing the revision. This avoids JavaScript style-diff edge cases without causing redundant terminal frames.

## Solid host nodes

Solid's compiler targets the universal renderer exports from `@ratatuix/solid`: `createElement`, `createTextNode`, `insert`, `insertNode`, `spread`, `setProp`, `effect`, and `memo`.

`RatatuixNode` is a thin local reconciliation handle with an ID, host type, parent, and ordered children. The local links exist because Solid's universal array reconciler asks for parent, first-child, and next-sibling relationships. Visible state remains authoritative in Rust.

| Solid host operation | Native mutation |
| --- | --- |
| `createElement` | `createElement` |
| `createTextNode` / `replaceText` | `createElement("text")`, `setText` |
| `insertNode` | `appendChild` or `insertBefore` |
| `removeNode` | `removeChild`, then deferred recursive `destroyElement` |
| `setProperty("style")` | complete `setStyle` |
| event property | JS registry update and native listener flag |
| `testId`, `autoFocus`, `tabIndex` | `setCustomProp` |

Destruction is deferred one microtask after removal. Solid can remove and synchronously reinsert the same node while reconciling a keyed collection; the deferred check distinguishes a move from a real deletion.

Production uses the bundled Bun preload or a Vite Solid plugin configured with `generate: "universal"` and `moduleName: "@ratatuix/solid"`. The package vendors Solid's small universal reconciler under its original MIT license so it can pin the terminal client runtime explicitly.

## Retained tree

Each `RetainedElement` stores:

- numeric ID and element type;
- optional style and text content;
- ordered child IDs and parent ID;
- event-type flags;
- `autoFocus`, `tabIndex`, and `testId`;
- custom property JSON;
- persistent x/y scroll offset.

Structural mutation semantics match a DOM:

- appending or inserting an existing child first detaches it from its old parent;
- `insertBefore` appends when its anchor is absent;
- destroying a node recursively destroys descendants and returns every ID;
- destroying a child removes the parent's reference;
- a node cannot parent itself.

The tree owns a monotonic retained revision. Visual and structural changes advance it. Identical text/style writes and listener-flag changes do not.

## Layout

Ratatuix uses [Taffy](https://github.com/DioxusLabs/taffy), the same layout engine GPUI uses internally.

A style number means terminal cells rather than pixels. Percentages remain relative strings such as `"50%"`. Before a draw, the retained tree is converted into a Taffy tree and computed against the current terminal width and height.

Text leaves use one shared grapheme-aware algorithm for measurement and paint:

- `unicode-segmentation` prevents splitting combining sequences and ZWJ emoji;
- `unicode-width` measures terminal cells rather than Unicode scalar count;
- normal whitespace wraps at word boundaries;
- words wider than the box hard-wrap at grapheme boundaries;
- `nowrap` and `pre` preserve their respective line behavior.

Using the same wrapping function on both paths prevents measured boxes and painted lines from disagreeing.

## Painting and ratatui diffing

Painting walks retained nodes in document order:

1. resolve inherited text color and terminal modifiers;
2. fill the visible background;
3. render a ratatui `Block` for borders and titles;
4. paint text into its clipped cell window;
5. recurse through children with accumulated scroll offsets and clips.

The painter records screen-space bounds, clips, paint order, painted text, and content spans. These records drive hit testing, locators, inspection, and scroll limits.

A complete frame is defined whenever a draw occurs. Ratatui compares that buffer with its previous buffer and emits only changed terminal cells.

## Dirty-driven redraw

There is no JavaScript frame timer and no native render spin loop.

```text
React commit ──┐
Solid update ──┤
Native scroll ─┼──► coalesced Draw command ──► retained revision check ──► draw
TTY resize ────┘                                      │
                                                      └── unchanged: return
```

`draw_queued` allows only one outstanding ordinary draw command. If several React commits or Solid updates arrive while the terminal thread is busy, the eventual draw sees the newest tree.

A draw is forced only for initialization or a resize. Otherwise the last painted revision must differ from the retained revision.

The terminal still redraws the complete logical frame because ratatui requires it for correct previous-buffer diffing. It does not repaint the complete physical screen.

## Threads

Production uses three execution contexts:

| Context | Responsibility |
| --- | --- |
| Node/Bun thread | React or Solid reactivity, mutation batching, JS event closures |
| terminal thread | terminal lifecycle, retained rendering, input dispatch decisions |
| input thread | `crossterm::event::poll/read`, forwarding input to the terminal thread |

The terminal thread blocks on a channel. The input thread polls with a bounded timeout so shutdown can join it and restore raw mode reliably.

`RatatuixRenderer.shutdown()` sends `Shutdown`, joins the terminal-owning thread, disables raw mode, disables mouse/paste capture, shows the cursor, and leaves the alternate screen. Process exit, SIGINT, SIGTERM, explicit `shutdown()`, and renderer drop all route through restoration.

## Event pipeline

```text
crossterm input
      │
      ▼
last PaintSnapshot hit test
      │ target id
      ▼
listener flags from target to root
      │ EventPayload per listening ancestor
      ▼ ThreadsafeFunction (non-blocking)
Node event loop
      │
      ▼
Map<elementId, Map<eventType, closure>>
      │
      ▼
React/Solid handler ──► reactive update ──► mutation commit
```

Rust stores only whether an element listens for an event. Closures never cross FFI. Payloads bubble in target-to-root order.

Mouse coordinates are terminal columns and rows. Wheel deltas are rows/columns. Resize events use element ID `0` and feed React's `useTerminalSize()` or Solid's `useTerminalDimensions()` through a global native-event subscription.

## Focus

Focus is a retained numeric element ID.

- `tabIndex={0}` joins document-order traversal.
- positive values sort before zero values.
- `tabIndex={-1}` is click/programmatically focusable and skipped by Tab.
- key/focus listeners also make an element focusable.
- `autoFocus` picks the first eligible mounted element after paint.

Clicking a focusable descendant changes focus before its click event. Blur and focus payloads are emitted when matching listeners exist.

## Scrolling

`overflow`, `overflowX`, or `overflowY` set to `"scroll"` creates a retained scroll container.

The painter clips descendants to the container's inner bounds and subtracts retained offsets while descending. It also records the unscrolled child span. Wheel and imperative `scrollTo()` updates clamp against that span, so the viewport cannot scroll permanently into blank space.

A scroll changes the retained revision and triggers one draw. An `onScroll` payload is emitted after the native offset changes.

## Testing architecture

`TestRatatuixRenderer` replaces the crossterm backend with ratatui's `TestBackend`. It reuses the retained tree, batch parser, Taffy layout, painter, bounds, hit testing, focus, and event payload types.

It does not use a PTY or parse ANSI output. Tests inspect the same cells ratatui would diff against a real terminal.

See [Testing](testing.md).

## Differences from gpuix

| gpuix | ratatuix |
| --- | --- |
| GPUI window and OS frame pump | blocking terminal command loop |
| GPU pixels | terminal cells |
| GPUI/Taffy layout | direct Taffy layout |
| GPU colors/compositing | terminal palette, indexed, or truecolor cells |
| border radius, opacity, shadows | line-drawing borders and text modifiers |
| GPUI scroll handles | retained, clamped cell offsets |
| GPU-backed screenshot tests | exact TestBackend cell assertions |
| paced JS event-loop tick on macOS | no tick or frame timer |
