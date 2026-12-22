// Deltas share immutable JSON subtrees. Reuse their canonical UTF-8 bytes
// across one reader, keeping the original UTF-16 length for the picker.
type Fragment = { bytes: Uint8Array; chars: number }
type Layout = { source: string[]; keys: string[]; prefixes: Fragment[] }
const utf8 = new TextEncoder()
const fragment = (json: string): Fragment => ({ bytes: utf8.encode(json), chars: json.length })
const comma = 44, openArray = 91, closeArray = 93, openObject = 123, closeObject = 125
const maxFragment = 8192
const maxMemoBytes = 1024 * 1024

// The caller must finish hashing before reusing this encoder.
export function positionEncoder(input: 'immutable' | 'live' = 'immutable') {
  let memo = new WeakMap<object, Fragment>()
  let memoBytes = 0
  const atoms = new Map<unknown, Fragment>()
  const prefixes = new Map<string, Fragment>()
  const shapes = new Map<string, Layout[]>()
  let slots = 2048
  let out = new Uint8Array(65536)
  let length = 0, chars = 0

  function reserve(n: number) {
    if (length + n <= out.length) return
    const next = new Uint8Array(Math.max(length + n, out.length * 2))
    next.set(out)
    out = next
  }

  function put({ bytes, chars: size }: Fragment) {
    chars += size
    reserve(bytes.length)
    out.set(bytes, length)
    length += bytes.length
  }

  function byte(c: number) {
    reserve(1)
    out[length++] = c
    chars++
  }

  function shape(value: object) {
    const source = Object.keys(value)
    const tag = source[0]
    const known = shapes.get(tag)
    if (known) candidates: for (const shape of known) {
      if (shape.source.length !== source.length) continue
      for (let i = 1; i < source.length; i++) {
        if (source[i] !== shape.source[i]) continue candidates
      }
      return shape
    }
    // Integer indices already come before string keys, in numeric order.
    let first = 0
    while (first < source.length) {
      const key = source[first]
      const n = Number(key)
      if (!Number.isInteger(n) || n < 0 || n >= 0xffffffff || String(n) !== key) break
      first++
    }
    const keys = source.slice(0, first).concat(source.slice(first).sort())
    const encoded = keys.map(key => {
      let prefix = prefixes.get(key)
      if (!prefix) {
        prefix = fragment(JSON.stringify(key) + ':')
        if (prefixes.size < 512 && key.length <= 64) prefixes.set(key, prefix)
      }
      return prefix
    })
    const layout = { source, keys, prefixes: encoded }
    if (source.length <= slots && (known?.length ?? 0) < 16 && keys.every(key => key.length <= 64)) {
      slots -= source.length
      if (known) known.push(layout)
      else shapes.set(tag, [layout])
    }
    return layout
  }

  function append(value: unknown) {
    if (typeof value !== 'object' || value === null) {
      let atom = atoms.get(value)
      if (!atom) {
        atom = fragment(JSON.stringify(value ?? null))
        if (atoms.size < 2048 && atom.bytes.length <= 128) atoms.set(value, atom)
      }
      put(atom)
      return
    }
    const hit = input === 'immutable' && memo.get(value)
    if (hit) { put(hit); return }
    const start = length, before = chars
    if (Array.isArray(value)) {
      byte(openArray)
      for (let i = 0; i < value.length; i++) {
        if (i) byte(comma)
        append(value[i])
      }
      byte(closeArray)
    } else {
      const fields = value as Record<string, unknown>
      const { keys, prefixes } = shape(fields)
      byte(openObject)
      for (let i = 0; i < keys.length; i++) {
        const child = fields[keys[i]]
        if (child === undefined) continue
        if (length > start + 1) byte(comma)
        put(prefixes[i])
        append(child)
      }
      byte(closeObject)
    }
    const size = length - start
    if (input === 'immutable' && size >= 20 && size <= maxFragment && memoBytes + size <= maxMemoBytes) {
      memo.set(value, { bytes: out.slice(start, length), chars: chars - before })
      memoBytes += size
    }
  }

  return (record: object) => {
    // Don't pin a large allocation on the cursor or stop caching new
    // positions after traversing the first part of a long recording.
    if (memoBytes > maxMemoBytes - maxFragment) {
      memo = new WeakMap()
      memoBytes = 0
    }
    length = chars = 0
    append(record)
    const bytes = out.subarray(0, length)
    if (out.length > 256 * 1024) out = new Uint8Array(65536)
    return { bytes, chars }
  }
}
