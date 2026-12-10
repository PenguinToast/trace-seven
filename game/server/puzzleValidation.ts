import { cards } from '../catalog.ts'
import { supported } from '../registry.ts'
import type { PublishedPuzzle } from '../puzzles/types.ts'
import type { Side } from '../types.ts'
import { isRecord, plain } from './validation.ts'
import { puzzleSolution } from './puzzleSolution.ts'

// This is an authoring boundary. Reject typos and illegal placements before
// playing the demonstration. These inventories aren't constructed decklists.
const serverId = (id: unknown) => typeof id === 'string' && /^(hq|rd|archives|remote[1-9]\d?)$/.test(id)
const integer = (n: unknown, min = 0, max = 99) => Number.isSafeInteger(n) && Number(n) >= min && Number(n) <= max
const text = (s: unknown, max = 2000) => plain(s, max) && !!s.trim()

function validate(value: unknown, label: string): asserts value is PublishedPuzzle {
  function require(ok: unknown, field: string): asserts ok {
    if (!ok) throw Error(label + ' · Invalid ' + field)
  }
  function object(v: unknown, field: string, keys: string) {
    require(isRecord(v), field)
    const allowed = keys.split(' ')
    for (const key of Object.keys(v)) require(allowed.includes(key), field + '.' + key)
    return v
  }
  function items(v: unknown, field: string, min = 0, max = 100): unknown[] {
    if (v === undefined && !min) return []
    require(Array.isArray(v) && v.length >= min && v.length <= max, field)
    return v
  }
  function card(id: unknown, field: string, side?: Side, types?: string[]) {
    require(typeof id === 'string' && supported.has(id), field + ' card')
    const c = cards[id]
    require((!side || side === c.side) && (!types || types.includes(c.type)), field + ' card ' + id)
    return c
  }
  function slots(v: unknown, field: string, side: Side, types: string[]) {
    return items(v, field, 0, 30).map(s => {
      if (typeof s === 'string') return card(s, field, side, types)
      const slot = object(s, field, 'id counters rezzed')
      const c = card(slot.id, field, side, types)
      if (slot.rezzed !== undefined)
        require(side === 'corp' && c.type !== 'agenda' && typeof slot.rezzed === 'boolean', field + ' rez state')
      if (slot.counters !== undefined) {
        require(isRecord(slot.counters), field + ' counters')
        for (const [k, n] of Object.entries(slot.counters))
          require(/^[a-z][a-zA-Z0-9]{0,40}$/.test(k) && !(k in Object.prototype) && integer(n), field + ' counter ' + k)
      }
      return c
    })
  }
  const p = object(value, 'puzzle', 'id title side difficulty art goal intel hints insight solution target clicks turns corp runner rig servers flags moves')
  require(plain(p.id, 80) && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(p.id), 'ID')
  label = p.id
  require(text(p.title, 120), 'title')
  require(p.side === 'corp' || p.side === 'runner', 'side')
  require(integer(p.difficulty, 1, 4), 'difficulty')
  require(integer(p.clicks, 0, 12), 'clicks')
  require(p.turns === undefined || integer(p.turns, 1, 5), 'turn limit')
  card(p.art, 'art')
  for (const field of ['goal', 'intel', 'insight']) require(text(p[field]), field)
  for (const s of items(p.hints, 'hints', 2, 2)) require(text(s), 'hint')
  for (const s of items(p.solution, 'solution', 1)) require(text(s), 'solution step')
  require(Array.isArray(p.moves), 'moves')
  for (const s of items(p.moves, 'moves', 0, 300))
    require(text(s) || Array.isArray(s) && s.length === 2 && text(s[0]) && integer(s[1], 1), 'move')

  const t = object(p.target, 'target', 'kind card count server')
  const agenda = t.kind === (p.side === 'runner' ? 'steal' : 'score')
  const trash = t.kind === 'trash'
  require(agenda || trash || t.kind === 'points' || (p.side === 'corp' && t.kind === 'flatline'), 'target kind')
  if (t.server !== undefined) require(agenda && serverId(t.server), 'target server')
  if (t.count !== undefined) require((agenda || trash) && integer(t.count, 1), 'target count')
  if (t.card !== undefined) {
    require(agenda || trash, 'target card')
    card(t.card, 'target', trash && p.side === 'corp' ? 'runner' : 'corp', agenda ? ['agenda'] : undefined)
  }

  for (const side of ['corp', 'runner'] as const) {
    const seat = object(p[side], side, 'identity credits tags hand deck discard scored')
    card(seat.identity, side, side, ['identity'])
    require(integer(seat.credits, 0, 999), side + ' credits')
    if (seat.tags !== undefined) require(side === 'runner' && integer(seat.tags), 'tags')
    for (const field of ['hand', 'deck', 'discard']) {
      for (const id of items(seat[field], field)) require(card(id, field, side).type !== 'identity', field + ' card')
    }
    for (const id of items(seat.scored, 'scored')) card(id, 'scored', 'corp', ['agenda'])
  }
  slots(p.rig, 'rig', 'runner', ['program', 'hardware', 'resource'])
  const sites = new Set<string>()
  for (const v of items(p.servers, 'servers', 0, 24)) {
    const s = object(v, 'server', 'id ice root')
    require(typeof s.id === 'string' && serverId(s.id) && !sites.has(s.id), 'server ID')
    sites.add(s.id)
    slots(s.ice, s.id, 'corp', ['ice'])
    const types = s.id.startsWith('remote') ? ['upgrade', 'asset', 'agenda'] : ['upgrade']
    const root = slots(s.root, s.id, 'corp', types)
    require(root.filter(c => c.type !== 'upgrade').length <= 1, s.id + ' contents')
  }
  if (p.flags !== undefined) {
    const flags = object(p.flags, 'flags', 'lastSteal mark:hq mark:rd mark:archives')
    for (const [key, n] of Object.entries(flags)) require(integer(n), 'flag ' + key)
  }
}

export function checkPuzzles(input: unknown): PublishedPuzzle[] {
  if (!Array.isArray(input) || !input.length) throw Error('Expected a nonempty array of puzzles')
  const ids = new Set<string>()
  for (const [index, p] of input.entries()) {
    validate(p, 'Puzzle ' + (index + 1))
    if (ids.has(p.id)) throw Error('Duplicate puzzle ID ' + p.id)
    ids.add(p.id)
    puzzleSolution(p)
  }
  return input
}
