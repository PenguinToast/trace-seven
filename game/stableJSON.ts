// Inputs are JSON data. Sort object keys recursively and preserve array order.
// Native JSON handles escaping, optional fields and integer-index ordering.
export function jsonEncoder(omit?: (key: string) => boolean) {
  function order(item: unknown): unknown {
    if (!item || typeof item !== 'object') return item
    if (Array.isArray(item)) return item.map(order)
    const fields: Record<string, unknown> = Object.create(null)
    for (const key of Object.keys(item).sort())
      if (!omit?.(key)) fields[key] = order((item as Record<string, unknown>)[key])
    return fields
  }
  return (value: unknown) => JSON.stringify(order(value))
}

export const stableJSON = jsonEncoder()
