import { cards } from '../catalog.ts'
import { supported } from '../registry.ts'
import { puzzleCounters, puzzleZones, type PublishedPuzzle, type Puzzle } from '../puzzles/types.ts'
import { central } from '../engine/state.ts'
import { readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { markedServers, puzzleZone } from '../puzzles/intel.ts'
import type { Side } from '../types.ts'
import { isRecord, plain } from './validation.ts'
import { puzzleSolution } from './puzzleSolution.ts'

// Validate a private copy and discard unknown fields at each level. Extra
// authoring data must not change ID comparisons or reach the public catalog.
const serverId = (id: unknown) => typeof id === 'string' && /^(hq|rd|archives|remote[1-9]\d?)$/.test(id)
const integer = (n: unknown, min = 0, max = 99) => Number.isSafeInteger(n) && Number(n) >= min && Number(n) <= max
const text = (s: unknown, max = 2000) => plain(s, max) && !!s.trim()

// The replay reader owns the schema, including nested costs and card
// references. Report only the paths it removed, never the supplied values.
function reportRemoved(before: unknown, after: unknown, path: string, ignored: Set<string>) {
  if (before === after) return
  if (Array.isArray(before) && Array.isArray(after)) {
    before.forEach((v, i) => reportRemoved(v, after[i], path + '[' + i + ']', ignored))
  } else if (isRecord(before) && isRecord(after)) {
    for (const key of Object.keys(before)) {
      const field = path + '.' + key
      if (Object.hasOwn(after, key)) reportRemoved(before[key], after[key], field, ignored)
      else ignored.add(field)
    }
  }
}

function validate(value: unknown, label: string, ignored?: Set<string>): asserts value is PublishedPuzzle {
  function require(ok: unknown, field: string): asserts ok {
    if (!ok) throw Error(label + ' · Invalid ' + field)
  }
  function object(v: unknown, field: string, keys: string) {
    require(isRecord(v), field)
    const allowed = keys.split(' ')
    for (const key of Object.keys(v)) {
      if (allowed.includes(key)) continue
      ignored?.add(field + '.' + key)
      delete v[key]
    }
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
  const p = object(value, 'puzzle', 'id title side difficulty art intel hints insight target clicks turns corp runner rig servers flags moves')
  require(plain(p.id, 80) && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(p.id), 'ID')
  label = p.id
  require(text(p.title, 120), 'title')
  require(p.side === 'corp' || p.side === 'runner', 'side')
  require(integer(p.difficulty, 1, 4), 'difficulty')
  require(integer(p.clicks, 0, 12), 'clicks')
  require(p.turns === undefined || integer(p.turns, 1, 5), 'turn limit')
  card(p.art, 'art')
  require(text(p.insight), 'insight')
  for (const s of items(p.hints, 'hints', 2, 2)) require(text(s), 'hint')
  require(Array.isArray(p.moves), 'moves')
  p.moves = items(p.moves, 'moves', 0, 300).map((input, i) => {
    const field = 'moves[' + i + ']'
    let move: PlaybackMove
    try { move = readPlaybackMove(input) }
    catch { throw Error(label + ' · Invalid ' + field + '. Expected a structured replay move.') }
    require(move.kind !== 'opening' && move.kind !== 'private' && move.kind !== 'legacy' && move.actor === p.side,
      field + '. Expected a decision by the solving seat.')
    if (ignored) reportRemoved(input, move, field, ignored)
    return move
  })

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
  for (const [i, entry] of items(p.intel, 'intel', 0, 24).entries()) {
    const field = 'intel[' + i + ']'
    if (typeof entry === 'string') {
      require(text(entry) && !/\{\w+\}/.test(entry), field + ' note')
      continue
    }
    const spec = object(entry, field, 'side resource zone server start count show counter')
    if ('resource' in spec || 'side' in spec) {
      const { side, resource } = spec
      require(Object.keys(spec).every(k => k === 'resource' || k === 'side'), field + ' resource')
      require(side === 'runner' || side === 'corp', field + ' side')
      if (resource === 'mark') require(side === 'runner' && markedServers(p as Puzzle).length === 1, field + ' marked server')
      else require(resource === 'credits' || (resource === 'tags' && side === 'runner') ||
        (resource === 'clicks' && side === p.side), field + ' resource')
      continue
    }
    const zone = puzzleZones.find(z => z === spec.zone)
    require(zone, field + ' zone')
    const { server, start = 1, count, show, counter } = spec
    const site = zone === 'root' || zone === 'ice'
    require(site ? typeof server === 'string' && (sites.has(server) || central(server))
      : server === undefined, field + ' server')
    const size = puzzleZone(p as Puzzle, zone, server as string | undefined).length
    require(integer(start, 1, Math.max(1, size)) && (count === undefined || integer(count, 1, size - Number(start) + 1)), field + ' range')
    require(show === undefined || show === 'cards' || show === 'contents' || show === 'types' || show === 'count', field + ' format')
    if (counter !== undefined)
      require((site || zone === 'rig') && size && show === undefined && (count === undefined || count === 1) &&
        puzzleCounters.some(c => c === counter), field + ' counter')
  }
}

export function checkPuzzles(input: unknown, ignored?: Set<string>): PublishedPuzzle[] {
  if (!Array.isArray(input) || !input.length) throw Error('Expected a nonempty array of puzzles')
  const ids = new Set<string>()
  return input.map((entry: unknown, index) => {
    const p = structuredClone(entry)
    validate(p, 'Puzzle ' + (index + 1), ignored)
    if (ids.has(p.id)) throw Error('Duplicate puzzle ID ' + p.id)
    ids.add(p.id)
    puzzleSolution(p)
    return p
  })
}
