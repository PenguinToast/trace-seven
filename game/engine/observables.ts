import type { Board } from './playbackDelta.ts'
import type { Viewer } from './projection.ts'

// These bits are part of the on-disk format. A bare fact is visible to
// everyone in its enclosing audience. A $v table narrows that audience,
// e.g. { uid: { $v: [5, 'c17', 2, 'hidden-0'] }, id: { $v: [5, 'ipo'] } }.
// A newly revealed card can thus change visibility without changing the
// identity of every other card in the zone.
const bits = { corp: 1, runner: 2, omni: 4, spectator: 8 } as const
export { bits as viewerBit }
const viewers = Object.keys(bits) as Viewer[]
type Boards = Partial<Record<Viewer, Board>>
export type Facts = { audience: number; board: Board }
type Sample = { bit: number; value: unknown }

function mask(rows: Sample[]) {
  return rows.reduce((bits, row) => bits | row.bit, 0)
}

function checkKey(key: string) {
  if (key === '$v' || key === '__proto__') throw Error('Invalid observable field')
}

// Keep optional fields at their original position. For example, a private
// draw event inserts the hand handles before its end-of-line coordinates.
// Appending them instead would invalidate byte comparisons of rolling views.
function fieldsOf(rows: Sample[]) {
  const fields = Object.keys(rows[0].value as Board)
  for (let i = 1; i < rows.length; i++) {
    const keys = Object.keys(rows[i].value as Board)
    let at = fields.length
    for (let j = keys.length - 1; j >= 0; j--) {
      const k = fields[j] === keys[j] ? j : fields.indexOf(keys[j])
      if (k < 0) fields.splice(at, 0, keys[j])
      else at = k
    }
  }
  return fields
}

// A caption may have a different cause for each viewer. Keep that field
// out of the alignment key but include it in the per-seat facts below.
function captionKey(item: Board) {
  return JSON.stringify(item?.cause ? { ...item, cause: undefined } : item)
}
const captions = new WeakMap<object, string>()

// A retained line belongs to the archive and has already been detached
// from the live game. Freeze its nested message and cause before reuse.
export function retainCaption<T extends Board>(item: T) {
  function freeze(value: object) {
    Object.freeze(value)
    for (const v of Object.values(value)) if (v && typeof v === 'object' && !Object.isFrozen(v)) freeze(v)
  }
  freeze(item)
  captions.set(item, captionKey(item))
  return item
}

// Private entries shift the seats' rolling windows independently. Group
// matching rows from the newest end (where the windows coincide again).
// With the same number of rows, prefer omni, which sees both seats' plays.
// The match is only a compression hint. Every seat consumes its own rows
// in its own order, including its own log offsets and revealed handles.
function windowFacts(rows: Sample[], audience: number, events: boolean) {
  const streams = rows.map(({ bit, value }) => {
    const items = value as Board[]
    const keys = items.map(item => events ? item?.kind : captions.get(item) ?? captionKey(item))
    return { bit, items, keys, i: items.length }
  })
  const result = []
  for (;;) {
    const first = streams.reduce((a, b) => a.i > b.i || (a.i === b.i && a.bit === bits.omni) ? a : b)
    if (!first.i) return result.reverse()
    const key = first.keys[first.i - 1]
    const matches = streams.filter(s => s.i && s.keys[s.i - 1] === key)
    result.push(collect(matches.map(s => ({ bit: s.bit, value: s.items[--s.i] })), audience))
  }
}

function groupOf(v: unknown) {
  return Array.isArray(v) ? Array : v && typeof v === 'object' ? Object : v
}

// Each recursive level owns its scratch rows. Only collected fields escape,
// so the next sibling can reuse the same viewer slots.
function sharedValue(group: unknown, rows: Sample[], audience: number, name?: string): unknown {
  if (group !== Object && group !== Array) return group
  if (group === Array && (name === 'events' || name === 'logMessages'))
    return windowFacts(rows, audience, name === 'events')
  const children: Sample[] = rows.map(({ bit }) => ({ bit, value: undefined }))
  if (group === Object) {
    const record: Board = {}
    for (const key of fieldsOf(rows)) {
      checkKey(key)
      for (let i = 0; i < rows.length; i++) {
        const parent = rows[i].value as Board
        children[i].value = Object.hasOwn(parent, key) ? parent[key] : undefined
      }
      const field = collect(children, audience, key)
      if (field !== undefined) record[key] = field
    }
    return record
  }
  let length = 0
  for (const row of rows) length = Math.max(length, (row.value as unknown[]).length)
  const result = []
  for (let i = 0; i < length; i++) {
    for (let j = 0; j < rows.length; j++) {
      const items = rows[j].value as unknown[]
      children[j].value = i < items.length ? items[i] ?? null : undefined
    }
    result.push(collect(children, audience))
  }
  return result
}

// Most fields have one scalar value or one container kind across viewers.
// A rolling window can have fewer rows than its inherited audience.
function collect(rows: Sample[], audience: number, name?: string): unknown {
  const first = groupOf(rows[0].value)
  let visible = 0
  for (const row of rows) {
    if (groupOf(row.value) !== first) return alternatives(rows, name)
    visible |= row.bit
  }
  if (first === undefined) return
  const value = sharedValue(first, rows, visible, name)
  return visible === audience ? value : { $v: [visible, value] }
}

function alternatives(rows: Sample[], name?: string) {
  const groups = new Map<unknown, Sample[]>()
  for (const row of rows) {
    if (row.value === undefined) continue
    const group = groupOf(row.value)
    const list = groups.get(group)
    if (list) list.push(row)
    else groups.set(group, [row])
  }
  const variants: unknown[] = []
  for (const [group, list] of groups) {
    const visible = mask(list)
    variants.push(visible, sharedValue(group, list, visible, name))
  }
  return { $v: variants }
}

export function captureFacts(boards: Boards): Facts {
  const rows = viewers.filter(viewer => boards[viewer]).map(viewer => ({ bit: bits[viewer], value: boards[viewer] }))
  const audience = mask(rows)
  if (!audience) throw Error('Missing observable facts')
  return { audience, board: collect(rows, audience) as Board }
}

type Projection = WeakMap<object, { audience: number; view: unknown }>

function project(value: unknown, bit: number, audience: number, memo?: Projection): unknown {
  if (!value || typeof value !== 'object') return value
  const cached = memo?.get(value)
  if (cached?.audience === audience) return cached.view
  const view = projectObject(value, bit, audience, memo)
  memo?.set(value, { audience, view })
  return view
}

function projectObject(value: object, bit: number, audience: number, memo?: Projection): unknown {
  if (Array.isArray(value)) {
    const result = []
    for (const item of value) {
      const entry = project(item, bit, audience, memo)
      if (entry !== undefined) result.push(entry)
    }
    return result
  }
  if ('$v' in value) {
    const table = value.$v
    if (!Array.isArray(table) || !table.length || table.length % 2 || Object.keys(value).length !== 1)
      throw Error('Invalid observable alternatives')
    let remaining = audience
    let result
    for (let i = 0; i < table.length; i += 2) {
      const visible = table[i]
      if (!Number.isInteger(visible) || !visible || (visible & remaining) !== visible)
        throw Error('Invalid observable audience')
      remaining &= ~visible
      if (bit & visible) result = project(table[i + 1], bit, visible, memo)
    }
    return result
  }
  const result: Board = {}
  for (const key of Object.keys(value)) {
    checkKey(key)
    const entry = project((value as Board)[key], bit, audience, memo)
    if (entry !== undefined) result[key] = entry
  }
  return result
}

function checkFacts({ audience, board }: Facts) {
  if (!Number.isInteger(audience) || audience < 1 || audience > 15 ||
      !board || typeof board !== 'object' || Array.isArray(board) || '$v' in board)
    throw Error('Invalid observable facts')
}

// Archive deltas preserve unchanged subtrees. Their projections can be
// shared only for the same viewer and inherited audience. Keep the mutable
// recovery and legacy replay views separate from these compact boards.
export function factReader(viewer: Viewer) {
  const bit = bits[viewer]
  const memo: Projection = new WeakMap()
  return (facts: Facts) => {
    checkFacts(facts)
    if (facts.audience & bit) return project(facts.board, bit, facts.audience, memo) as Board
  }
}

export function projectFacts(facts: Facts, only?: Viewer): Boards {
  checkFacts(facts)
  const { audience, board } = facts
  const boards: Boards = {}
  for (const seat of viewers) if ((!only || seat === only) && (audience & bits[seat]))
    boards[seat] = project(board, bits[seat], audience) as Board
  return boards
}
