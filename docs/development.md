# Development

## Prerequisites

- Rust stable, installed through rustup;
- Bun 1.4;
- Node.js 24 for Tegami release commands;
- a terminal supported by crossterm;
- Xcode command-line tools on macOS or the corresponding native toolchain on Linux/Windows.

Application consumers need Node.js 18 or newer. Node 24 is a repository tooling requirement, not a runtime requirement of the published renderer.

## Install

```bash
bun install
```

The workspace contains:

```text
packages/native    Rust cdylib, native runtime, generated napi loader/types
packages/react     React reconciler, JSX runtime, hooks, test harness
packages/solid     Solid universal renderer, compiler plugin, hooks, tests
examples           runnable React and Solid terminal applications
scripts            release and documentation tooling
docs               Blume documentation site, architecture and testing guides
```

## Task orchestration

[Turborepo](https://turborepo.dev) runs every task over Bun workspaces.
Turborepo supports Bun 1.2 and later; this repository pins Bun 1.4.0 through
`packageManager`, so no second package manager is required.

`turbo.json` declares the task graph. Tasks resolve their own ordering, so
`bun run test` builds the native addon first without a hand-written chain:

```text
@ratatuix/native#build  ->  @ratatuix/react#build   ->  @ratatuix/examples#typecheck
                        ->  @ratatuix/solid#build   ->  @ratatuix/solid#test
docs#build              (independent, runs in parallel)
```

Two overrides exist because the root defaults are wrong for those packages:

- [`packages/native/turbo.json`](../packages/native/turbo.json) declares
  `index.js`, `index.d.ts`, and `*.node` as build outputs. napi-rs generates
  them, but they are tracked files, so the glob must not apply repo-wide.
  Inputs are scoped to Rust sources, so editing a Markdown file cannot
  invalidate a native build.
- [`packages/solid/turbo.json`](../packages/solid/turbo.json) makes `test`
  depend on the package's own `build`. Compiled JSX imports
  `@ratatuix/solid`, which resolves through package exports to `dist`.

Unchanged inputs replay from cache. A second `bun run check` reports
`FULL TURBO` and finishes in milliseconds. Delete `.turbo/` to force a
cold run.

## Common commands

```bash
bun run build                 # release native addon + both adapters + docs site
bun run build:native:debug    # faster native development build
bun run build:react           # React declarations and ESM
bun run build:solid           # Solid declarations, ESM, compiler plugin
bun run build:docs            # static documentation site
bun run test                  # Cargo + Vitest + Bun tests
bun run check                 # complete local gate
bun run dev:docs              # documentation site on localhost:4321
bun run example:react         # React alternate-screen TUI
bun run example:solid         # Solid alternate-screen TUI
```

The complete check expands to:

```bash
turbo run lint typecheck test build check:docs
```

Individual task families:

```bash
bun run lint                  # cargo fmt --check + clippy
bun run typecheck             # example type checking
bun run test:native
bun run test:react
bun run test:solid
bun run check:docs
```

Examples stay outside Turborepo. A terminal application drawing to the
alternate screen cannot share a terminal with a task runner's output.

## Native development

The Rust crate is [`packages/native`](../packages/native). napi-rs generates:

- `index.js`: the cross-platform loader;
- `index.d.ts`: JavaScript declarations derived from `#[napi]` exports;
- `ratatuix-native.<target>.node`: the local native binary.

Build after a Rust or napi signature change:

```bash
bun run build:native:debug
```

Then restart every process that loaded `@ratatuix/native`. Node's `process.dlopen()` does not have a matching unload operation. Requiring a newly built `.node` file in the same process does not replace live native state.

Rust-only logic can be tested without building the Node addon:

```bash
cd packages/native
cargo test
cargo clippy --all-targets -- -D warnings
```

### Generated files

`packages/native/index.js` and `packages/native/index.d.ts` are committed because they are the package loader and public declaration surface. Regenerate both with napi-rs; do not hand-edit them.

Native `.node` files, Cargo targets, adapter `dist` directories, and generated platform package directories are build output and stay uncommitted.

## React development

The React package entry point is [`packages/react/src/index.ts`](../packages/react/src/index.ts); reconciler, hooks, types, and testing modules sit beside it.

```bash
bun run build:react
bun run test:react
```

React-only changes do not require a native rebuild unless the shared `NativeRenderer` contract changed.

The package's own TypeScript build uses React's JSX source to avoid self-resolving its generated `dist` declarations. Consumer projects opt into `@ratatuix/react` through their own `jsxImportSource`.

## Solid development

The Solid package entry point is [`packages/solid/src/index.ts`](../packages/solid/src/index.ts). It exports Solid's compiler-facing universal operations, lifecycle, hooks, JSX namespace, and TestBackend harness.

```bash
bun run build:solid
bun run test:solid
```

Tests require both top-level and `[test]` Bun preloads so `babel-preset-solid` compiles TSX with `generate: "universal"`. The published preload performs the same transform for applications. Vite users configure `vite-plugin-solid` with `moduleName: "@ratatuix/solid"`.

`packages/solid/src/universal.ts` is derived from Solid's universal reconciler under MIT; keep [`THIRD_PARTY_NOTICES.md`](../THIRD_PARTY_NOTICES.md) aligned when updating it.

### Hot remount

Each adapter's `render()` stores its own renderer/root slot on `globalThis`. Under `bun --hot`, reevaluating the entry module disposes the old framework tree and mounts a fresh one against the same native terminal host.

This is a remount rather than state-preserving Fast Refresh. Framework state resets; native terminal ownership remains stable.

## Documentation

Markdown links are checked without network access:

```bash
bun run check:docs
```

The checker ignores generated/build directories, validates relative file links, and requires linked directories to contain a README.

Keep code examples aligned with the exported APIs and use fixed-width spaces deliberately in TestBackend snapshots.

## CI

[`.github/workflows/ci.yml`](../.github/workflows/ci.yml) runs on pushes to `main` and pull requests.

It performs:

- Rust formatting, Clippy with warnings denied, and unit tests;
- React and Solid builds, adapter tests, example type checks, and documentation links;
- six release-mode native builds:
  - `aarch64-apple-darwin`;
  - `x86_64-apple-darwin`;
  - `aarch64-unknown-linux-gnu`;
  - `x86_64-unknown-linux-gnu`;
  - `aarch64-pc-windows-msvc`;
  - `x86_64-pc-windows-msvc`;
- React/Vitest and Solid/Bun TestBackend tests against the Linux x64 addon;
- Node addon load checks on macOS arm64, Linux x64, and Windows x64.

## Versioning with Tegami

[Tegami](https://tegami.fuma-nama.dev/) manages changelogs, synchronized versions, the version pull request, publish intent, git tags, and GitHub releases.

Configuration lives in [`scripts/tegami.mts`](../scripts/tegami.mts). `@ratatuix/native`, `@ratatuix/react`, and `@ratatuix/solid` belong to the `ratatuix` group with:

- `syncBump: true`: all packages receive the same bump;
- `syncGitTag: true`: one tag and GitHub release represent the product release.

### Add a change

Run the interactive command with Node 24:

```bash
bun run tegami
```

Or write an explicit fragment:

```md
---
packages:
  "group:ratatuix": patch
---

### Fix clipped wide glyphs

Wide glyphs no longer leave stale cells at the scroll boundary.
```

Bump headings/types:

- `major` / `#` for breaking changes;
- `minor` / `##` for features;
- `patch` / `###` for fixes.

Every user-visible package change should include a fragment under `.tegami/`.

### Release flow

[`.github/workflows/release.yml`](../.github/workflows/release.yml) runs on `main`:

1. With pending changelogs and no publish lock, `tegami ci` updates package versions and changelogs, updates `bun.lock`, writes `.tegami/publish-lock.yaml`, and opens a **Version Packages** pull request.
2. Merging that pull request puts the publish lock on `main`.
3. The next release run builds six native artifacts.
4. napi-rs creates target npm packages and moves every artifact into place.
5. The release job verifies six `.node` files, runs the full quality gate, and calls `tegami ci`.
6. napi-rs's `prepublishOnly` hook publishes per-platform packages.
7. Tegami publishes `@ratatuix/native`, `@ratatuix/react`, and `@ratatuix/solid`, creates the synchronized git tag, and creates the GitHub release.

The publish lock is committed release intent. Do not delete or edit it to recover a failed publish; retry the same workflow with the same artifacts after inspecting registry state.

### Pull request previews

Tegami release previews use two workflows:

- `tegami-pr.yml` runs untrusted pull-request code with read-only permissions and uploads Markdown;
- `tegami-pr-comment.yml` runs from the default branch with comment permission and posts that artifact.

Do not merge them into a `pull_request_target` workflow. That would give untrusted code a writable token.

## npm trusted publishing

The release workflow grants `id-token: write` and sets npm provenance. Configure npm trusted publishers for all root packages before the first release:

- package: `@ratatuix/native`;
- package: `@ratatuix/react`;
- package: `@ratatuix/solid`;
- repository: `tarkaworks/ratatuix`;
- workflow: `release.yml`.

The napi-rs prepublish hook also publishes generated platform packages under the `@ratatuix` scope. The npm organization and workflow identity must be allowed to create/publish those package names.

No long-lived npm token is required after trusted publishing is configured.

## Native release artifacts

The release matrix uploads one `.node` artifact per target. The publish job runs:

```bash
cd packages/native
bun run npm:dirs
bun run artifacts
```

`napi create-npm-dirs` creates platform package directories. `napi artifacts` copies downloaded binaries into those directories and the native root. The workflow fails unless it finds exactly six platform binaries.

`prepublishOnly` runs:

```bash
napi pre-publish -t npm --no-gh-release
```

It versions and publishes the six platform packages and adds exact optional dependencies to `@ratatuix/native`. `--no-gh-release` leaves git tags and GitHub release creation to Tegami, preventing duplicate release identities.

Never run that command locally with registry credentials unless intentionally publishing. Its `--dry-run` mode is exposed as:

```bash
cd packages/native
bun run prepublish:dry
```

For a tarball preview that cannot run publishing lifecycle scripts:

```bash
npm pack --dry-run --ignore-scripts
```

## Release recovery

npm publication is not transactional. If a release stops after some platform packages publish:

1. stop automatic retries;
2. inspect every platform package and all root package versions with `npm view`;
3. retain the exact original binaries;
4. retry the same publish lock and version;
5. never rebuild different binaries under a partially published version.

napi-rs skips standard already-published package errors and can fill missing target packages on retry. Tegami's publish task status similarly skips root packages already present at the locked version.
