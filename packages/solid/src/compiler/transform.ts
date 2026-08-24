import { transformAsync } from "@babel/core"
// @ts-expect-error Babel presets do not publish TypeScript declarations.
import typescriptPreset from "@babel/preset-typescript"
// @ts-expect-error babel-preset-solid does not publish TypeScript declarations.
import solidPreset from "babel-preset-solid"

export interface TransformSolidSourceOptions {
  filename: string
  moduleName?: string
}

export function stripQueryAndHash(path: string): string {
  const searchIndex = path.indexOf("?")
  const hashIndex = path.indexOf("#")
  const indexes = [searchIndex, hashIndex].filter((index) => index >= 0)
  const end = indexes.length > 0 ? Math.min(...indexes) : undefined
  return end === undefined ? path : path.slice(0, end)
}

function solidClientRuntimePlugin() {
  const rewrite = (path: { node: { source?: { value: string } } }): void => {
    const source = path.node.source
    if (!source) return
    if (source.value === "solid-js") source.value = "solid-js/dist/solid.js"
    else if (source.value === "solid-js/store") {
      source.value = "solid-js/store/dist/store.js"
    }
  }
  return {
    visitor: {
      ImportDeclaration: rewrite,
      ExportNamedDeclaration: rewrite,
      ExportAllDeclaration: rewrite,
    },
  }
}

export async function transformSolidSource(
  source: string,
  options: TransformSolidSourceOptions,
): Promise<string> {
  const filename = stripQueryAndHash(options.filename)
  const transformed = await transformAsync(source, {
    filename,
    configFile: false,
    babelrc: false,
    plugins: [solidClientRuntimePlugin],
    presets: [
      [
        solidPreset,
        {
          moduleName: options.moduleName ?? "@ratatuix/solid",
          generate: "universal",
        },
      ],
      [typescriptPreset, { allExtensions: true, isTSX: true }],
    ],
  })
  return transformed?.code ?? source
}
