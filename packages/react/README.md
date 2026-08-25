# @ratatuix/react

React bindings for [ratatui](https://github.com/ratatui/ratatui), powered by `react-reconciler`, napi-rs, and `@ratatuix/native`.

```bash
bun add @ratatuix/react react
```

```json
{
  "compilerOptions": {
    "jsx": "react-jsx",
    "jsxImportSource": "@ratatuix/react"
  }
}
```

```tsx
import { render } from "@ratatuix/react"

function App() {
  return (
    <div style={{ width: "100%", height: "100%", alignItems: "center" }}>
      <text style={{ color: "cyan", bold: true }}>hello ratatui</text>
    </div>
  )
}

render(<App />, { title: "ratatuix" })
```

The package exports:

- `render`, `shutdown`, `createRenderer`, `createRoot`, and `flushSync`;
- typed `<div>` and `<text>` JSX elements;
- `useRatatuix`, `useRatatuixRequired`, and `useTerminalSize`;
- `createTestRoot`, `TestRenderer`, and `TestLocator`;
- all host, style, event, and renderer types.

Testing helpers are also available from `@ratatuix/react/testing`.

See the [main README](https://github.com/tarkaworks/ratatuix#readme), [architecture guide](https://github.com/tarkaworks/ratatuix/blob/main/docs/content/docs/core-concepts/architecture.mdx), and [testing guide](https://github.com/tarkaworks/ratatuix/blob/main/docs/content/docs/testing/index.mdx).
