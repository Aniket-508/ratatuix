import type { NativeRenderer } from "../types/host.js"
import { unregisterEventHandlers } from "./event-registry.js"

export type MutationTuple = (number | string | boolean | object | null)[]

const BATCHED_METHODS: Record<string, true> = {
  createElement: true,
  appendChild: true,
  removeChild: true,
  insertBefore: true,
  setStyle: true,
  setText: true,
  setEventListener: true,
  setRoot: true,
  setCustomProp: true,
}

/**
 * Queue DOM-like mutations and cross napi once at React's commit boundary.
 *
 * Style/custom-prop objects remain objects until the outer `JSON.stringify`,
 * avoiding the double JSON parse/copy that gpuix's first batching pass needed.
 */
export function wrapWithBatching(inner: NativeRenderer): NativeRenderer {
  if (typeof inner.applyBatch !== "function") {
    return new Proxy(inner, {
      get(target, property: string | symbol): unknown {
        if (property === "setStyle") {
          return (id: number, style: string | object): void => {
            target.setStyle(id, typeof style === "string" ? style : JSON.stringify(style))
          }
        }
        if (property === "setCustomProp") {
          return (
            id: number,
            key: string,
            value: string | object | number | boolean | null,
          ): void => {
            target.setCustomProp(id, key, JSON.stringify(value ?? null))
          }
        }
        const value = Reflect.get(target, property)
        return typeof value === "function" ? value.bind(target) : value
      },
    })
  }

  const batchable = inner as NativeRenderer & { applyBatch(json: string): number[] }
  let queue: MutationTuple[] = []

  return new Proxy(inner, {
    get(_target, property: string | symbol): unknown {
      if (property === "commitMutations") {
        return (): void => {
          if (queue.length === 0) {
            batchable.commitMutations()
            return
          }
          const destroyedIds = batchable.applyBatch(JSON.stringify(queue))
          for (const id of destroyedIds) unregisterEventHandlers(id)
          queue = []
        }
      }

      if (property === "destroyElement") {
        return (id: number): number[] => {
          queue.push(["destroyElement", id])
          return []
        }
      }

      if (property === "setCustomProp") {
        return (...args: MutationTuple): void => {
          queue.push(["setCustomPropValue", ...args])
        }
      }

      if (typeof property === "string" && BATCHED_METHODS[property]) {
        return (...args: MutationTuple): void => {
          queue.push([property, ...args])
        }
      }

      const value = Reflect.get(batchable, property)
      return typeof value === "function" ? value.bind(batchable) : value
    },
  })
}
