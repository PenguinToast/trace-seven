/** Offline, acting-seat link diagnostic. No policy, search or AI memory.
 * bun bench/rust/link_probe.ts --games 12 .neural/ts-129-heads-b/control .neural/ts-129-heads-c/control
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { parseArgs } from 'node:util'
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Action, Face, Side, View } from '../../types.ts'
import { encode } from '../neural/encode2.ts'
import { auditor, type Workload } from './audit.ts'
import { observation, POLICY_LIMIT, RunHistory } from './tensor.ts'

type Row = ReturnType<typeof observation>
type List = Readonly<Record<string, number>>
type Address = { slot: number; path: string; zone: number; duplicate: boolean }
type Link = { role: string; face?: Address }
const prints = new Map(Object.keys(cards).sort().map((id, i) => [id, i + 1]))

// Only current projection paths are diagnostic output. Raw handles are local
// lookup keys. Registrations and facts never identify a physical copy.
function paths(v: View, board: number[][]) {
  const cards = new Map<string, Address>(), servers = new Map<string, Address>()
  const copies = new Map<number, number>()
  let cursor = board.findIndex(b => b[1] === 3)
  function address(path: string, zone: number): Address {
    if (board[cursor]?.[1] !== zone) throw Error('Unexpected projected path ' + path)
    return { slot: ++cursor, path, zone, duplicate: false }
  }
  function visit(f: Face, path: string, zone: number) {
    const ref = address(path, zone)
    // Opposing hand placeholders do not identify a selectable copy.
    if ((zone === 5 || zone === 6) && !f.id) return
    if (cards.has(f.uid)) throw Error('Duplicate projected handle at ' + path)
    cards.set(f.uid, ref)
    const id = board[ref.slot - 1][0]
    if (id) copies.set(id, (copies.get(id) ?? 0) + 1)
    f.hosted?.forEach((child, i) => visit(child, path + '.hosted.' + i, 17))
  }
  for (const side of ['corp', 'runner'] as const) {
    const i = Number(side === 'runner')
    visit(v[side].identity, side + '.identity', 3 + i)
    for (const [j, zone] of (['hand', 'discard', 'scored', 'other'] as const).entries())
      v[side][zone].forEach((f, k) => visit(f, side + '.' + zone + '.' + k, 5 + 2 * j + i))
  }
  v.rig.forEach((f, i) => visit(f, 'rig.' + i, 13))
  for (const s of v.servers) {
    servers.set(s.id, address(s.id, 14))
    s.ice.forEach((f, i) => visit(f, s.id + '.ice.' + i, 15))
    s.root.forEach((f, i) => visit(f, s.id + '.root.' + i, 16))
  }
  const prefix = cursor
  if (v.focus && !cards.has(v.focus.uid)) visit(v.focus, 'focus', 18)
  if (cursor > prefix + 1 || board.slice(cursor).some(b => b[1] <= 18))
    throw Error('Unsupported nested focus layout')
  for (const ref of cards.values()) ref.duplicate = (copies.get(board[ref.slot - 1][0]) ?? 0) > 1
  const card = (uid?: string) => uid ? cards.get(uid) : undefined
  const focus = card(v.focus?.uid)
  function resolve(a: Action) {
    const source: Link = card(a.card) ? { role: 'card', face: card(a.card) }
      : card(a.accessUid) ? { role: 'accessTool', face: card(a.accessUid) }
      : focus ? { role: 'focus', face: focus } : { role: 'none' }
    const mode = typeof a.mode === 'string' && servers.has(a.mode) ? a.mode : undefined
    const destination = a.server ?? a.fixedServer ?? a.serverInstall?.server ?? mode
    const server = destination && servers.get(destination)
    const ice = card(v.run?.ice)
    const only = a.runTargets?.length === 1 ? servers.get(a.runTargets[0]) : undefined
    const target: Link = card(a.target) ? { role: 'target', face: card(a.target) }
      : card(a.triggerSubject) ? { role: 'subject', face: card(a.triggerSubject) }
      : server ? { role: 'server', face: server }
      : card(a.breakQuote?.ice) ? { role: 'quotedIce', face: card(a.breakQuote?.ice) }
      : ice && a.subIndex !== undefined ? { role: 'subIndex', face: ice }
      : ice && (a.dynamic === 'pump' || a.dynamic === 'auto-pump-and-break' || a.breakCount)
        ? { role: 'dynamicIce', face: ice }
      : only ? { role: 'soleRun', face: only } : { role: 'none' }
    return { source, target }
  }
  return { prefix, focus, resolve }
}

/** E153 links only. Do not add captions, memory, choice labels, prices or
 * extra facts from the reference. RunHistory is the original compact 8 one.
 * Both projections receive the same already observed previous action here.
 */
export function inspectLinks(v: View, opponent: List, previous?: readonly number[], history = new RunHistory()) {
  const base = observation(v, opponent, previous, true, true, true, history, false, true)
  const full = encode(v, opponent, {}, previous)
  const { prefix, focus, resolve } = paths(v, full.board)
  const board = base.board.slice(0, prefix).map((b, i) => {
    const face = full.board[i]
    if (![0, 1, 2, 3, 20, 21].every(k => b[k] === face[k])) throw Error('Unaligned face layout')
    if (b[1] < 3 || b[1] === 14) return b
    if (face[15] !== Number(focus?.slot === i + 1)) throw Error('Unexpected focus marker')
    const copy = b.slice()
    copy[15] = face[15]
    return copy
  })
  // Replace synthetic access and all its addresses together. A detached
  // focus is its own projected face, even when another copy is visible.
  if (focus?.zone === 18) board.push(full.board[prefix].slice())
  const tail = base.board.slice(prefix + Number(base.board[prefix]?.[1] === 18))
  if (tail.some(b => b[1] <= 18) || base.board.some(b => b[20] > prefix || b[21] > prefix))
    throw Error('Compact fact would be retargeted')
  const links = v.actions.map(resolve)
  const actions = base.actions.map((a, i) => {
    const { source, target } = links[i], ref = full.actions[i]
    const row = a.slice()
    row[2] = source.face?.slot ?? 0
    row[3] = target.face?.slot ?? 0
    row[0] = prints.get(v.actions[i].id ?? v.actions[i].accessSource ?? '') ?? board[row[2] - 1]?.[0] ?? 0
    const pointed = board[(row[3] || row[2]) - 1]
    row[24] = pointed?.[2] ?? 0
    row[25] = pointed?.[3] ?? 0
    if (![0, 1, 2, 3, 24, 25].every(k => row[k] === ref[k])) throw Error('Unaligned projected action ' + i)
    return row
  })
  return { base, focus, links, row: { state: base.state, board: board.concat(tail), actions } }
}

/** Cache only result.actions[chosen] for this actor on each observed menu.
 * Reuse one RunHistory per game. No diagnostic paths enter the policy row. */
export function linkedObservation(v: View, opponent: List, previous?: readonly number[], history = new RunHistory()): Row {
  return inspectLinks(v, opponent, previous, history).row
}

const counts = () => ({ options: 0, changed: 0, chosenChanged: 0, source: 0, target: 0,
  missingSource: 0, missingTarget: 0, print: 0, coordinates: 0 })
type Table = Record<string, ReturnType<typeof counts>>
const table = (...keys: string[]): Table => Object.assign(Object.create(null), Object.fromEntries(keys.map(k => [k, counts()])))
const summary = () => ({
  // changedMenus counts differences in the current options only. Focus-only
  // board changes and differences carried into zone 22 are separate.
  skipped: 0, menus: 0, voluntary: 0, changedMenus: 0, changedVoluntary: 0, previousChanged: 0,
  focus: 0, duplicateFocus: 0, offBoardFocus: 0, syntheticRemoved: 0, focusOnly: 0,
  all: counts(), byKind: table(), bySource: table(), byTarget: table(), byFocus: table(),
  tags: table('access', 'accessTool', 'duplicateSource', 'duplicateTarget', 'soleRun', 'subject',
    'quotedIce', 'quoteTargetsIce', 'quoteTargetsServer', 'quoteTargetsOther', 'dynamicIceInArchives'),
})

function record(stats: ReturnType<typeof summary>, v: View, result: ReturnType<typeof inspectLinks>, chosen: number) {
  const { base, row, focus, links } = result
  stats.menus++
  stats.voluntary += Number(v.actions.length > 1)
  stats.focus += Number(!!focus)
  stats.duplicateFocus += Number(!!focus?.duplicate)
  stats.offBoardFocus += Number(focus?.zone === 18)
  stats.syntheticRemoved += Number(base.board.length > row.board.length)
  let changed = false
  v.actions.forEach((a, i) => {
    const old = base.actions[i], next = row.actions[i], { source, target } = links[i]
    const src = old[2] !== next[2], dst = old[3] !== next[3], id = old[0] !== next[0]
    const coords = old[24] !== next[24] || old[25] !== next[25]
    const any = src || dst || id || coords
    changed ||= any
    function add(t: ReturnType<typeof counts>) {
      t.options++
      t.changed += Number(any)
      t.chosenChanged += Number(any && chosen === i)
      t.source += Number(src)
      t.target += Number(dst)
      t.missingSource += Number(src && !old[2])
      t.missingTarget += Number(dst && !old[3])
      t.print += Number(id)
      t.coordinates += Number(coords)
    }
    const count = (t: Table, key: string) => add(t[key] ??= counts())
    add(stats.all)
    count(stats.byKind, a.access ? 'access.' + a.access : a.pickPurpose ? a.kind + '.' + a.pickPurpose : a.kind)
    count(stats.byFocus, focus?.zone.toString() ?? 'none')
    count(stats.bySource, source.role)
    count(stats.byTarget, target.role)
    if (a.access) count(stats.tags, 'access')
    if (a.accessSource || a.accessUid) count(stats.tags, 'accessTool')
    if (source.face?.duplicate) count(stats.tags, 'duplicateSource')
    if (target.face?.duplicate) count(stats.tags, 'duplicateTarget')
    if (a.runTargets?.length === 1) count(stats.tags, 'soleRun')
    if (a.triggerSubject) count(stats.tags, 'subject')
    if (target.role === 'dynamicIce' && target.face?.zone === 7) count(stats.tags, 'dynamicIceInArchives')
    if (a.breakQuote) {
      count(stats.tags, 'quotedIce')
      count(stats.tags, target.face?.zone === 15 ? 'quoteTargetsIce'
        : target.face?.zone === 14 ? 'quoteTargetsServer' : 'quoteTargetsOther')
    }
  })
  stats.changedMenus += Number(changed)
  stats.changedVoluntary += Number(changed && v.actions.length > 1)
  if (!changed && (row.board.length !== base.board.length || (focus &&
      row.board[focus.slot - 1].some((n, k) => n !== base.board[focus.slot - 1][k])))) stats.focusOnly++
}

export function probe(directories: string[], games: number, bypass = false, start = 0) {
  if (!directories.length || !Number.isSafeInteger(games) || games < 1 || !Number.isSafeInteger(start) || start < 0)
    throw Error('Expected trace directories, positive --games count per trace and nonnegative --start')
  const seats = { corp: summary(), runner: summary() }
  const seeds = new Set<string>()
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  for (const dir of directories) {
    const read = (ext: string) => JSON.parse(readFileSync(join(dir, '0000' + ext + '.json'), 'utf8'))
    const spec: Workload = read(''), choices: number[][] = read('.choices')
    auditor(spec) // Validate the original registrations, without replaying twice.
    if (seeds.has(spec.seed) || !Array.isArray(choices) || choices.length !== spec.games || start + games > spec.games)
      throw Error('Repeated seed or incomplete trace')
    seeds.add(spec.seed)
    for (let deal = start; deal < start + games; deal++) {
      const [corp, runner] = spec.pairs[deal % spec.pairs.length]
      const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
        corp.format === runner.format ? corp.format : undefined, timing, 'headless')
      const history = new RunHistory(), previous: Partial<Record<Side, number[]>> = {}
      const changed = { corp: false, runner: false }
      let index = 0, steps = 0
      while (!game.winner) {
        if (++steps > POLICY_LIMIT) throw Error('Incomplete manual replay')
        const side = game.actingSeat, v = game.project(side)
        const sole = v.actions.length === 1 && v.actions[0].kind === 'continue'
        const list = side === 'corp' ? runner.cards : corp.cards
        const result = bypass && sole ? undefined : inspectLinks(v, list, previous[side], history)
        // Archive compression and the observation experiment are independent.
        const pick = spec.forced_passes && sole && steps > 1 ? 0 : choices[deal][index++]
        if (!Number.isSafeInteger(pick) || !v.actions[pick]) throw Error('Invalid choice at ' + deal + '/' + steps)
        const stats = seats[side]
        if (result) {
          record(stats, v, result, pick)
          stats.previousChanged += Number(changed[side])
          previous[side] = result.row.actions[pick]
          changed[side] = [0, 24, 25].some(k => result.row.actions[pick][k] !== result.base.actions[pick][k])
        } else stats.skipped++
        game.apply(side, v.actions[pick].key)
      }
      if (index !== choices[deal].length) throw Error('Trailing choices at deal ' + deal)
    }
  }
  return { seeds: [...seeds], start, gamesPerSeed: games, bypass, ...seats }
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({ allowPositionals: true, options: {
    games: { type: 'string', default: '12' }, start: { type: 'string', default: '0' },
    'forced-passes': { type: 'boolean' },
  } })
  console.log(JSON.stringify(probe(positionals, Number(values.games), values['forced-passes'], Number(values.start))))
}
