import { cards } from '../catalog.ts'
import { supported } from '../registry.ts'
import { puzzleCounters, puzzleZones, type PublishedPuzzle, type Puzzle } from '../puzzles/types.ts'
import { central } from '../engine/state.ts'
import { readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { markedServers, puzzleZone } from '../puzzles/intel.ts'
import { stableJSON } from '../stableJSON.ts'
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

function validate(value: unknown, ignored?: Set<string>): asserts value is PublishedPuzzle {
  let label = 'Puzzle'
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
  const p = object(value, 'puzzle', 'id title side difficulty art intel hints insight target clicks turns corp runner rig servers flags moves replies preferWhen alternatives')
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
  function decision(input: unknown, field: string, side: Side) {
    let move: PlaybackMove
    try { move = readPlaybackMove(input) }
    catch { throw Error(label + ' · Invalid ' + field + '. Expected a structured replay move.') }
    require(move.kind !== 'opening' && move.kind !== 'private' && move.kind !== 'legacy' && move.actor === side,
      field + '. Expected a decision by ' + side + '.')
    if (ignored) reportRemoved(input, move, field, ignored)
    return move
  }
  const solver = p.side
  const plans = new Set<string>()
  const alternatives = items(p.alternatives, 'alternatives', 0, 7)
  let firstWindow: string | undefined
  function line(l: Record<string, unknown>, prefix: string) {
    require(Array.isArray(l.moves), prefix + 'moves')
    l.moves = items(l.moves, prefix + 'moves', 0, 300).map((m, i) => decision(m, prefix + 'moves[' + i + ']', solver))
    const windows: Record<string, PlaybackMove> = {}
    let opening: string | undefined
    for (const [i, entry] of items(l.replies, prefix + 'replies', alternatives.length ? 1 : 0, 24).entries()) {
      const field = prefix + 'replies[' + i + ']'
      const r = object(entry, field, 'turn clicks move')
      require(integer(r.turn, 1, Number(p.turns ?? 1) - 1) && integer(r.clicks, 1, 12), field + ' action window')
      const key = r.turn + '/' + r.clicks
      opening ??= key
      require(!windows[key], field + ' duplicate action window')
      windows[key] = r.move = decision(r.move, field + '.move', solver === 'corp' ? 'runner' : 'corp')
    }
    const plan = stableJSON(windows)
    require(!plans.has(plan), prefix + 'duplicate opponent plan')
    plans.add(plan)
    firstWindow ??= opening
    require(opening === firstWindow, prefix + 'first reply window')
    if (l.preferWhen !== undefined) {
      require(alternatives.length, prefix + 'preferWhen without alternatives')
      for (const [i, entry] of items(l.preferWhen, prefix + 'preferWhen', 1, 8).entries()) {
        const field = prefix + 'preferWhen[' + i + ']'
        const rule = object(entry, field, 'rigMissing facedownArchives server ice advancement')
        require(Object.keys(rule).length, field)
        if ('rigMissing' in rule) card(rule.rigMissing, field, 'runner', ['program', 'hardware', 'resource'])
        for (const count of ['facedownArchives', 'ice', 'advancement'])
          if (count in rule) require(integer(rule[count]), field + '.' + count)
        const site = 'ice' in rule || 'advancement' in rule
        require(site ? serverId(rule.server) : !('server' in rule), field + '.server')
      }
    }
  }
  line(p, '')
  for (const [i, entry] of alternatives.entries()) {
    const field = 'alternatives[' + i + ']'
    const other = object(entry, field, 'moves replies preferWhen')
    line(other, field + '.')
  }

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

export function checkPuzzle(input: unknown, ignored?: Set<string>): PublishedPuzzle {
  if (!isRecord(input)) throw Error('Expected a single puzzle object')
  const p = structuredClone(input)
  validate(p, ignored)
  for (let i = 0; i <= (p.alternatives?.length ?? 0); i++) puzzleSolution(p, i)
  return p
}
