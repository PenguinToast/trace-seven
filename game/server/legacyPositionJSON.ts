import { isRecord } from './validation.ts'

function ordered(value: unknown): unknown {
  if (!isRecord(value)) return value
  return Object.fromEntries(Object.keys(value).sort().map(k => [k, value[k]]))
}

// Deltas share immutable JSON subtrees. Reuse short ones, but leave large
// objects in pieces until the final join so we don't copy the whole engine
// and board at every nesting level. SHA-256 still covers the writer's exact
// bytes, including unknown fields.
export function legacyPositionJSON() {
  const memo = new WeakMap<object, string>()
  const prefixes = new Map<string, string>()
  function append(value: unknown, parts: string[]) {
    if (!value || typeof value !== 'object') {
      parts.push(JSON.stringify(value))
      return
    }
    const hit = memo.get(value)
    if (hit !== undefined) {
      parts.push(hit)
      return
    }
    const start = parts.length
    if (Array.isArray(value)) {
      parts.push('[')
      for (let i = 0; i < value.length; i++) {
        if (i) parts.push(',')
        append(value[i], parts)
      }
      parts.push(']')
    } else {
      const fields = value as Record<string, unknown>
      let keys = Object.keys(fields)
      // JS enumerates integer indices first, even on the writer's sorted object.
      if (keys.length > 1) keys = /^\d/.test(keys[0]) ? Object.keys(ordered(fields) as object) : keys.sort()
      parts.push('{')
      for (const key of keys) {
        if (fields[key] === undefined) continue
        if (parts.length > start + 1) parts.push(',')
        let prefix = prefixes.get(key)
        if (prefix === undefined) {
          prefix = JSON.stringify(key) + ':'
          if (prefixes.size < 1024 && key.length <= 64) prefixes.set(key, prefix)
        }
        parts.push(prefix)
        append(fields[key], parts)
      }
      parts.push('}')
    }
    let length = 0
    for (let i = start; i < parts.length; i++) {
      length += parts[i].length
      if (length > 4096) return
    }
    const json = parts.slice(start).join('')
    parts.length = start
    parts.push(json)
    memo.set(value, json)
  }
  return (record: object) => {
    const parts: string[] = []
    append(record, parts)
    return parts.join('')
  }
}
