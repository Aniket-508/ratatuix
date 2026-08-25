# @ratatuix/native

Native napi-rs renderer for [ratatuix](https://github.com/tarkaworks/ratatuix).

This is the low-level package consumed by `@ratatuix/react` and `@ratatuix/solid`. It contains the retained Rust element tree, shared JavaScript batching/event runtime, Taffy layout, ratatui painter, crossterm event pipeline, and platform-specific native loader.

Most applications should install a framework adapter instead:

```bash
bun add @ratatuix/react react
# or
bun add @ratatuix/solid solid-js
```

Direct construction is intended for custom renderers and tooling:

```ts
import { RatatuixRenderer } from "@ratatuix/native"

const renderer = new RatatuixRenderer()

renderer.createElement(1, "text")
renderer.setText(1, "hello")
renderer.setRoot(1)
renderer.init({ title: "native ratatuix" })
renderer.commitMutations()
```

Tests can use `TestRatatuixRenderer`, which renders through ratatui's `TestBackend` without taking over a TTY.

See the [main README](https://github.com/tarkaworks/ratatuix#readme) and [architecture guide](https://github.com/tarkaworks/ratatuix/blob/main/docs/content/docs/core-concepts/architecture.mdx).
