import { plugin as registerBunPlugin } from "bun"
import type { BunPlugin } from "bun"

import { stripQueryAndHash, transformSolidSource } from "./transform.js"

const stateKey = Symbol.for("ratatuix.solid.transform")

type TransformState = {
  installed: boolean
  moduleName?: string
}

type GlobalTransformState = typeof globalThis & {
  [stateKey]?: TransformState
}

export interface SolidTransformPluginOptions {
  moduleName?: string
}

function state(): TransformState {
  const globalState = globalThis as GlobalTransformState
  globalState[stateKey] ??= { installed: false }
  return globalState[stateKey]
}

export function createSolidTransformPlugin(
  options: SolidTransformPluginOptions = {},
): BunPlugin {
  return {
    name: "ratatuix-solid",
    setup(build): void {
      build.onLoad(
        { filter: /[/\\]node_modules[/\\]solid-js[/\\]dist[/\\]server\.js(?:[?#].*)?$/ },
        async (args) => {
          const path = stripQueryAndHash(args.path).replace("server.js", "solid.js")
          return { contents: await Bun.file(path).text(), loader: "js" }
        },
      )

      build.onLoad(
        {
          filter:
            /[/\\]node_modules[/\\]solid-js[/\\]store[/\\]dist[/\\]server\.js(?:[?#].*)?$/,
        },
        async (args) => {
          const path = stripQueryAndHash(args.path).replace("server.js", "store.js")
          return { contents: await Bun.file(path).text(), loader: "js" }
        },
      )

      build.onLoad(
        { filter: /^(?!.*[/\\]node_modules[/\\]).*\.[cm]?[jt]sx(?:[?#].*)?$/ },
        async (args) => {
          const path = stripQueryAndHash(args.path)
          const contents = await transformSolidSource(await Bun.file(path).text(), {
            filename: path,
            moduleName: options.moduleName ?? state().moduleName,
          })
          return { contents, loader: "js" }
        },
      )
    },
  }
}

export function ensureSolidTransformPlugin(
  options: SolidTransformPluginOptions = {},
): boolean {
  const current = state()
  if (options.moduleName) current.moduleName = options.moduleName
  if (current.installed) return false
  registerBunPlugin(createSolidTransformPlugin(options))
  current.installed = true
  return true
}

const solidTransformPlugin = createSolidTransformPlugin()
export default solidTransformPlugin
