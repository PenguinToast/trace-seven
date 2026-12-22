import type { Decision, Piece } from './api.ts'
import { namedDesign, pricedChoice, wireTerms } from './choices.ts'
import { stableJSON } from '../stableJSON.ts'

const handleBytes = 14
export type CopyRun = (index: number) => string
export type OpeningDeal = { next: number; order: Piece[]; uid: CopyRun; size: number; drawn: number }

// Detach the complete ASCII run before returning control to card effects.
// A nested call can then safely reuse the FFI scratch buffer.
function copyRun(first: number, handles: string): CopyRun {
  return index => {
    const start = (index - first) * handleBytes
    if (start < 0 || start >= handles.length) throw Error('Copy outside deal')
    return handles.slice(start, start + handleBytes)
  }
}

type Wire = { version: 'h1'; scope: string; branch: number }
type Symbols = {
  trace7_sample(seed: Buffer, len: number, counter: number, domain: number, out: Buffer): number
  trace7_shuffle(seed: Buffer, len: number, counter: number, uid: number, cards: number, out: Buffer): number
  trace7_deal(seed: Buffer, len: number, counter: number, uid: number, count: number, returned: number, size: number, corp: number, out: Buffer, capacity: number): number
  trace7_key(kind: number, key: Buffer, len: number, index: number, data: Buffer, size: number, out: Buffer, capacity: number): number
}

// Most action terms contain only ordered tuples and scalar values. Object
// fields (e.g. counter prices) must retain stableJSON's sorted key order.
function tuple(value: unknown): boolean {
  return value === null || typeof value !== 'object' || Array.isArray(value) && value.every(tuple)
}

// The live match owns all three counters. The library is stateless, so a
// restored decision and an uninterrupted one always use the same stream.
function load(path: string) {
  const { dlopen } = process.getBuiltinModule('node:module').createRequire(import.meta.url)('bun:ffi')
  const api: Symbols = dlopen(path, {
    trace7_sample: { args: ['buffer', 'u32', 'f64', 'f64', 'buffer'], returns: 'f64' },
    trace7_shuffle: { args: ['buffer', 'u32', 'f64', 'f64', 'u32', 'buffer'], returns: 'f64' },
    trace7_deal: { args: ['buffer', 'u32', 'f64', 'f64', 'u32', 'u32', 'u32', 'u8', 'buffer', 'u32'], returns: 'f64' },
    trace7_key: { args: ['u8', 'buffer', 'u32', 'f64', 'buffer', 'u32', 'buffer', 'u32'], returns: 'u32' },
  }).symbols

  // No borrowed view escapes the call. Unusually large naming prompts get
  // disposable buffers so an infrequent offer cannot pin memory per worker.
  const scratch = Buffer.alloc(8192)
  const empty = Buffer.alloc(1)
  const bytes = (s: string) => s ? Buffer.from(s) : empty
  const output = (size: number) => size <= scratch.length ? scratch : Buffer.allocUnsafe(size)
  function key(kind: number, secret: string, index: number, data: string, size: number) {
    const seed = bytes(secret), input = bytes(data)
    const n = api.trace7_key(kind, seed, secret ? seed.length : 0, index, input, data ? input.length : 0, scratch, size)
    if (!n) throw Error('Invalid key input')
    return scratch.toString('ascii', 0, n)
  }

  // JSON string escaping keeps each canonical fragment on exactly one line.
  // The HMAC prefix ends before the final value, so Rust can reuse it while
  // signing or verifying an entire offer without parsing each rule's terms.
  function batch(secret: string, wire: Wire, generation: number | string, d: Decision, keys: string[]) {
    const prefix = JSON.stringify([wire.version, 'offer', wire.scope, wire.branch, generation]).slice(0, -1) + ','
    const lines = [String(generation), prefix, ...keys]
    const only = keys.length === 1 ? keys[0] : undefined
    const design = only?.includes('/') ? only.slice(only.indexOf('/') + 1) : undefined
    for (const o of d.options) {
      const name = namedDesign(o)
      // An unrelated public design cannot match a single named pick.
      if (only && name !== design) {
        lines.push('')
        continue
      }
      const terms = [pricedChoice(d, o), wireTerms(o), d.funding?.cost]
      lines.push((name ?? '') + '\t' + (tuple(terms) ? JSON.stringify(terms) : stableJSON(terms)))
    }
    const size = keys.length ? 4 * keys.length : 43 * d.options.length
    const data = Buffer.from(lines.join('\n')), seed = bytes(secret), out = output(size)
    if (api.trace7_key(4, seed, secret ? seed.length : 0, keys.length, data, data.length, out, size)) return out
  }

  return {
    uid: (seed: string, index: number) => key(0, seed, index, '', handleBytes),
    handles(seed: string, first: number, count: number) {
      const input = bytes(seed), size = count * handleBytes, out = output(size)
      if (api.trace7_key(0, input, seed ? input.length : 0, first, empty, 0, out, size) !== size)
        throw Error('Invalid copy run')
      return copyRun(first, out.toString('ascii', 0, size))
    },
    action: (seed: string, index: number, kind: string, uid: string) => key(1, seed, index, kind + '/' + uid, 14),
    reissue: (secret: string, generation: number, offer: string) => key(2, secret, generation, offer, 30),
    sign: (secret: string, canonical: string) => key(3, secret, 0, canonical, 43),

    random(seed: string, index: number, n: number) {
      const input = bytes(seed)
      const next = api.trace7_sample(input, seed ? input.length : 0, index, n, scratch)
      if (next < 0 || !Number.isSafeInteger(next)) throw Error('Invalid random domain')
      return { next, value: scratch.readUInt32LE() }
    },
    shuffle(seed: string, index: number, uid: number, deck: Piece[]) {
      if (!deck.length) return index
      const input = bytes(seed), out = output(deck.length * 18)
      const next = api.trace7_shuffle(input, seed ? input.length : 0, index, uid, deck.length, out)
      if (next < 0 || !Number.isSafeInteger(next)) throw Error('Invalid shuffle')
      const before = deck.slice()
      let offset = deck.length * 4
      for (let i = 0; i < deck.length; i++, offset += 14) {
        const piece = deck[i] = before[out.readUInt32LE(i * 4)]
        piece.uid = out.toString('ascii', offset, offset + 14)
      }
      return next
    },
    deal(seed: string, index: number, first: number, deck: Piece[], returned: Piece[], size: number, corp: boolean): OpeningDeal {
      // trace7_deal numbers slots from the returned hand through the old
      // deck. Its output stores the draw count, permutation and UID runs.
      const slots = returned.length ? returned.concat(deck) : deck
      const start = 4 * (slots.length + 1)
      const shuffled = returned.length + slots.length
      const capacity = start + handleBytes * (shuffled + Math.min(slots.length, size))
      const input = bytes(seed), out = output(capacity)
      const next = api.trace7_deal(input, seed ? input.length : 0, index, first, slots.length, returned.length, size, +corp, out, capacity)
      if (next < 0 || !Number.isSafeInteger(next)) throw Error('Invalid opening')
      const drawn = out.readInt32LE()
      const order = new Array<Piece>(slots.length)
      for (let i = 0; i < order.length; ++i) order[i] = slots[out.readUInt32LE(4 * (i + 1))]
      const uid = copyRun(first, out.toString('ascii', start, start + (shuffled + Math.max(0, drawn)) * handleBytes))
      return { next, order, uid, size, drawn }
    },
    offer(secret: string, wire: Wire, generation: number | string, d: Decision) {
      if (!d.options.length) return []
      const out = batch(secret, wire, generation, d, [])
      if (!out) throw Error('Invalid menu')
      return d.options.map((o, i) => {
        const name = namedDesign(o)
        return generation + '.' + out.toString('ascii', i * 43, (i + 1) * 43) + (name ? '/' + name : '')
      })
    },
    select(secret: string, wire: Wire, generation: number | string, d: Decision, keys: string[]) {
      if (!keys.length) return []
      if (keys.some(k => k.includes('\n') || !k.startsWith(generation + '.'))) return
      const out = batch(secret, wire, generation, d, keys)
      if (out) return keys.map((_, i) => out.readUInt32LE(i * 4))
    },
  }
}

export const nativeEntropy = typeof process !== 'undefined' && process.versions?.bun && process.env.TRACE7_NATIVE_ENTROPY
  ? load(process.env.TRACE7_NATIVE_ENTROPY) : undefined
