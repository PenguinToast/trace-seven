// Inputs are JSON data. Sort object keys recursively and preserve array order.
// Native JSON handles escaping, optional fields and integer-index ordering.
export function jsonEncoder({ immutable, omit }: {
  immutable?: boolean; omit?: (key: string) => boolean
} = {}) {
  // Only immutable archive trees can reuse the ordered objects across calls.
  const memo = immutable ? new WeakMap<object, object>() : undefined
  function order(item: unknown): unknown {
    if (!item || typeof item !== 'object') return item
    const hit = memo?.get(item)
    if (hit) return hit
    let sorted: object
    if (Array.isArray(item)) sorted = item.map(order)
    else {
      const fields: Record<string, unknown> = Object.create(null)
      for (const key of Object.keys(item).sort())
        if (!omit?.(key)) fields[key] = order((item as Record<string, unknown>)[key])
      sorted = fields
    }
    memo?.set(item, sorted)
    return sorted
  }
  return (value: unknown) => JSON.stringify(order(value))
}

export const stableJSON = jsonEncoder()
