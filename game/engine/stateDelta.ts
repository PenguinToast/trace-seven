import { sameJSON } from './playbackDelta.ts'

// Both sides are normalized JSON. Keep references to unchanged children so
// extending one branch cannot change its parent or a sibling after a rewind.
// [] keeps a value, [value] installs one, null deletes an object field.
// A splice at -1 drops the front and appends to a rolling window.
type Splice = [at: number, remove: number, ...insert: unknown[]]
type Fields = { [key: string]: StateDelta | null }
export type StateDelta = [] | [unknown] | Splice | Fields

const object = (x: unknown): x is Record<string, unknown> => x !== null && typeof x === 'object' && !Array.isArray(x)

// A rolling log may contain identical adjacent messages. Only reuse a
// suffix after comparing the entire overlap, including event metadata.
function roll(old: unknown[], next: unknown[]): Splice | Fields | undefined {
  for (let first = Math.max(1, old.length - next.length); first < old.length - 1; first++) {
    const keep = old.length - first
    let prefix = keep
    while (prefix && sameJSON(old[first + prefix - 1], next[prefix - 1])) prefix--
    if (!prefix) return [-1, first, ...next.slice(keep)]
    // A private message may expire one seat's oldest entry before
    // another's. Only the start of the retained window changes audience.
    if (prefix <= 2 && keep - prefix >= 4) {
      const edits: Fields = { '': [-1, first, ...next.slice(keep)] }
      for (let i = 0; i < prefix; i++) {
        const change = changes(old[first + i], next[i])
        if (change) edits[first + i] = change
      }
      return edits
    }
  }
}

function arrayChanges(old: unknown[], next: unknown[]): StateDelta | undefined {
  let end = Math.min(old.length, next.length)
  let splice: Splice | undefined
  if (old.length !== next.length) {
    // Strip an unchanged tail before comparing positions. Drawing from
    // the top of a deck then costs a single deletion, even for deep lists.
    let tail = 0
    while (tail < end && sameJSON(old[old.length - tail - 1], next[next.length - tail - 1])) tail++
    end -= tail
    splice = [end, old.length - tail - end, ...next.slice(end, next.length - tail)]
  }
  let edits: Fields | undefined
  let count = 0
  for (let i = 0; i < end; i++) {
    const child = changes(old[i], next[i])
    if (child) {
      (edits ??= Object.create(null))[i] = child
      count++
    }
  }
  if (!edits) return splice
  if (count > 1 && count * 2 >= end) {
    const window = roll(old, next)
    if (window) return window
  }
  // The empty string is never an array index. A single delta may both
  // advance an existing effect frame and push a nested payment.
  if (splice) edits[''] = splice
  return edits
}

function changes(old: unknown, next: unknown): StateDelta | undefined {
  if (old === next) return
  if (Array.isArray(old) && Array.isArray(next)) return arrayChanges(old, next)
  if (!object(old) || !object(next)) return [next]
  let edits: Fields | undefined
  for (const key of Object.keys(old))
    if (!Object.hasOwn(next, key)) (edits ??= Object.create(null))[key] = null
  for (const key of Object.keys(next)) {
    const child = changes(Object.hasOwn(old, key) ? old[key] : undefined, next[key])
    if (child) (edits ??= Object.create(null))[key] = child
  }
  return edits
}

export function stateDelta(previous: unknown, next: unknown): StateDelta {
  return changes(previous, next) ?? []
}

function check(ok: unknown): asserts ok {
  if (!ok) throw Error('Invalid state delta')
}

function spliceArray(result: unknown[], edit: StateDelta | null) {
  check(Array.isArray(edit) && edit.length >= 2)
  const [at, remove, ...insert] = edit as Splice
  check(Number.isSafeInteger(at) && at >= -1 && at <= result.length &&
    Number.isSafeInteger(remove) && remove >= 0 && remove <= result.length - Math.max(at, 0))
  if (at === -1) return result.slice(remove).concat(insert)
  return result.slice(0, at).concat(insert, result.slice(at + remove))
}

function apply(old: unknown, edit: StateDelta): unknown {
  if (Array.isArray(edit)) {
    if (edit.length === 1) {
      const value = edit[0]
      check(value !== undefined && !(object(old) && object(value)) && !(Array.isArray(old) && Array.isArray(value)))
      return value
    }
    check(old !== undefined)
    if (!edit.length) return old
    check(Array.isArray(old))
    return spliceArray(old, edit)
  }
  check(object(edit))
  if (Array.isArray(old)) {
    const result = old.slice()
    for (const key of Object.keys(edit)) {
      if (key === '') continue
      const i = Number(key)
      const child = edit[key]
      check(String(i) === key && Number.isSafeInteger(i) && i >= 0 && i < old.length && child !== null)
      result[i] = apply(old[i], child)
    }
    return Object.hasOwn(edit, '') ? spliceArray(result, edit['']) : result
  }
  check(object(old))
  const result = { ...old }
  for (const key of Object.keys(edit)) {
    const child = edit[key]
    const present = Object.hasOwn(old, key)
    if (child === null) {
      check(present)
      delete result[key]
    } else {
      const value = apply(present ? old[key] : undefined, child)
      // A JSON field named __proto__ is ordinary data.
      if (key === '__proto__') Object.defineProperty(result, key, { value, enumerable: true, writable: true, configurable: true })
      else result[key] = value
    }
  }
  return result
}

export function applyStateDelta<T>(previous: T | undefined, delta: StateDelta): T {
  return apply(previous, delta) as T
}
