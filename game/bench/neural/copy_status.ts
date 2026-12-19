/**
 * Offline public-copy diagnostic. From game/ with compact-9 pass WORKLOAD.json,
 * WORKLOAD.choices.json and WORKLOAD.audit.json (one or more rotations):
 * bun bench/neural/copy_status.ts --start replayed --stride 17 --games 24 WORKLOAD.json ...
 * --start N uses a fixed first deal instead of the rotation's sole repaired deal.
 * Count newly distinguishable pairs, not predicted logits or gains in play.
 * Both encoders see the same recorded choices, including forced observations.
 * Each feature is tested alone. selected counts recorded picks within split
 * groups, outside counts the alternatives picked on other affected menus.
 * residualExclusivePairs still tie here but differ in the other baseline.
 * activated only means a current-turn event references that copy's ability.
 * withTurn counts tied menus where the visible events reach the turn start.
 */
import { readFileSync } from 'node:fs'
import { isDeepStrictEqual as equal, parseArgs } from 'node:util'
import { type Memory, observeDecision, rememberAction } from '../../ai/memory.ts'
import { Match } from '../../engine.ts'
import { coversEvents, eventCursor, eventsSince, type EventCursor } from '../../engine/eventWindow.ts'
import type { BoardEvent, Face, Side, View } from '../../types.ts'
import { auditor, type Workload } from '../rust/audit.ts'
import { forcedPasses, policyObservation, RunHistory } from '../rust/tensor.ts'
import { category, exclusivePairs, ties } from './choice_equivalence.ts'
import { encode } from './encode2.ts'

type Profile = 'compact9' | 'full2'
type Menu = Pick<ReturnType<typeof encode>, 'board' | 'actions'>
const features = ['spent', 'limits', 'installed', 'activated', 'retained', 'otherActions'] as const
type Feature = typeof features[number]

// Same physical prefix as encode2. Check both walks before attaching anything.
function physical(v: View, a: Menu, b: Menu) {
  let i = a.board.findIndex(row => row[1] === 3)
  const faces = new Map<number, Face>()
  function expect(zone: number) {
    if (a.board[i]?.[1] !== zone || b.board[i]?.[1] !== zone) throw Error('Physical layout mismatch')
    return ++i
  }
  function visit(face: Face, zone: number) {
    faces.set(expect(zone), face)
    for (const child of face.hosted ?? []) visit(child, 17)
  }
  for (const [side, p] of [v.corp, v.runner].entries()) {
    visit(p.identity, 3 + side)
    for (const [pile, cards] of [p.hand, p.discard, p.scored, p.other].entries())
      for (const f of cards) visit(f, 5 + side + pile * 2)
  }
  for (const f of v.rig) visit(f, 13)
  for (const s of v.servers) {
    expect(14)
    for (const f of s.ice) visit(f, 15)
    for (const f of s.root) visit(f, 16)
  }
  if (v.focus && a.board[i]?.[1] === 18) visit(v.focus, 18)
  if ([a, b].some(m => m.board.slice(i).some(row => row[1] <= 18))) throw Error('Unmapped physical row')
  return faces
}

// One tracker per seat in a single forward replay. Consume only the
// structured events available at this seat's own decision boundaries.
export class TurnLinks {
  private cursor?: EventCursor
  private used?: Set<string>

  observe(window: { events: BoardEvent[], eventCount?: number }) {
    if (window.eventCount === undefined) throw Error('Expected a structured event count')
    const contiguous = this.cursor && coversEvents(window, this.cursor)
    if (!contiguous) this.used = undefined
    const pending = contiguous ? eventsSince(window, this.cursor!) : window.events
    for (const e of pending) {
      if (e.kind === 'turn') this.used = new Set()
      if (e.action?.kind === 'ability') this.used?.add(e.action.uid)
    }
    this.cursor = eventCursor(window)
    return this.used as ReadonlySet<string> | undefined
  }
}

// The event suffix may start halfway through a turn. A missing beginning
// supplies no evidence either way. Ignore private handles except for joins.
export function statuses(v: Pick<View, 'actions' | 'events'>, faces: Map<number, Face>,
  retained?: ReadonlySet<string>) {
  const events = v.events ?? [], since = events.findLastIndex(e => e.kind === 'turn')
  const used = new Set(since < 0 ? [] : events.slice(since).flatMap(e =>
    e.action?.kind === 'ability' ? [e.action.uid] : []))
  const bySlot = new Map<number, Record<Feature, string | number>>()
  for (const [slot, f] of faces) {
    const limits = [f.turnLimits, f.runLimits].map(list => (list ?? []).map(a => a.used))
    const other = v.actions.filter(a => a.card === f.uid).map(a =>
      JSON.stringify([a.kind, a.dynamic, a.abilityMode, a.abilityIndex, a.creditCost, a.breakCount])).sort()
    bySlot.set(slot, { spent: +limits.some(list => list.includes(true)), limits: JSON.stringify(limits),
      installed: +!!f.installedThisTurn, activated: +used.has(f.uid),
      retained: +(retained?.has(f.uid) ?? false), otherActions: JSON.stringify(other) })
  }
  return { bySlot, completeTurn: since >= 0, tracked: retained !== undefined }
}

// Local equality classes appended to the row are a diagnostic only. Passing
// through ties() also tests incoming messages from hosts' children and members.
export function augmented(profile: Profile, v: Pick<View, 'actions'>, menu: Menu,
  status: ReturnType<typeof statuses>, key: Feature) {
  const codes = new Map<string | number, number>()
  const board = menu.board.map((row, i) => {
    const value = status.bySlot.get(i + 1)?.[key]
    if (value === undefined) return row
    if (!codes.has(value)) codes.set(value, codes.size + 1)
    return row.concat(codes.get(value)!)
  })
  return ties(profile, v.actions, { board, actions: menu.actions }).effective
}

function counts() {
  return { menus: 0, groups: 0, pairs: 0, selected: 0 }
}
function split() {
  return { ...counts(), residualExclusivePairs: 0, chosen: {} as Record<string, number>,
    outside: {} as Record<string, number>, installedChosen: 0 }
}
function summary() {
  return { exact: counts(), effective: counts(), copyPairs: 0, exclusivePairs: 0, withTurn: 0, tracked: 0,
    zones: {} as Record<string, number>, spent: split(), limits: split(), installed: split(),
    activated: split(), retained: split(), otherActions: split() }
}
function add(hist: Record<string, number>, key: string, n = 1) {
  hist[key] = (hist[key] ?? 0) + n
}
function count(stats: ReturnType<typeof summary>, profile: Profile, v: View, chosen: number,
  menu: Menu, status: ReturnType<typeof statuses>, base: ReturnType<typeof ties>, other: number[][]) {
  for (const key of ['exact', 'effective'] as const) {
    const groups = base[key], bucket = stats[key]
    bucket.menus += +(groups.length > 0)
    bucket.groups += groups.length
    bucket.pairs += exclusivePairs(groups, [])
    bucket.selected += +groups.some(g => g.includes(chosen))
  }
  const groups = base.effective
  if (!groups.length) return
  stats.withTurn += +status.completeTurn
  stats.tracked += +status.tracked
  stats.exclusivePairs += exclusivePairs(groups, other)
  const address = (g: number[]) => [2, 3].find(c => g.some(i => menu.actions[i][c] !== menu.actions[g[0]][c]))
  for (const g of groups) {
    const col = address(g), pairs = g.length * (g.length - 1) / 2
    if (category(g.map(i => v.actions[i])) === 'copies') stats.copyPairs += pairs
    add(stats.zones, col ? String(menu.board[menu.actions[g[0]][col] - 1]?.[1] ?? 0) : 'same', pairs)
  }
  for (const key of features) {
    const next = augmented(profile, v, menu, status, key), bucket = stats[key]
    bucket.residualExclusivePairs += exclusivePairs(next, other)
    const changed = groups.filter(g => exclusivePairs([g], next) > 0)
    if (!changed.length) continue
    bucket.menus++
    bucket.groups += changed.length
    bucket.pairs += exclusivePairs(changed, next)
    const picked = changed.find(g => g.includes(chosen)), move = v.actions[chosen]
    add(picked ? bucket.chosen : bucket.outside, move.dynamic ?? move.kind)
    bucket.selected += +!!picked
    const col = picked && address(picked)
    if (col && key === 'installed' && status.bySlot.get(menu.actions[chosen][col])?.installed)
      bucket.installedChosen++
  }
}

function main() {
  const { positionals, values } = parseArgs({ allowPositionals: true, options: {
    games: { type: 'string', default: '1' }, stride: { type: 'string', default: '1' },
    start: { type: 'string', default: '0' },
  } })
  if (!positionals.length || new Set(positionals).size !== positionals.length ||
      positionals.some(p => !p.endsWith('.json'))) throw Error('Expected distinct workload paths')
  const games = Number(values.games), stride = Number(values.stride)
  const result = { games: 0, steps: 0, observations: 0, menus: 0, options: 0, compact9: summary(), full2: summary() }
  for (const path of positionals) {
    const read = (suffix = '') => JSON.parse(readFileSync(path.slice(0, -5) + suffix + '.json', 'utf8'))
    const spec: Workload = read(), audit = read('.audit'), choices: number[][] = read('.choices')
    const verify = auditor(spec, 'reference')
    if (!spec.current_links || !spec.forced_passes) throw Error('Expected compact 9 pass')
    const start = values.start === 'replayed'
      ? (audit.replayed?.length === 1 ? audit.replayed[0] : undefined) : Number(values.start)
    if (![games, stride, start].every(Number.isSafeInteger) || start < 0 || start >= spec.games ||
        games < 1 || games > spec.games || stride < 1 || stride > spec.games) throw Error('Invalid sample')
    const seen = new Set<number>()
    for (let n = 0, deal = start; n < games; n++, deal = (deal + stride) % spec.games) {
      if (seen.has(deal)) throw Error('Repeated deal within rotation')
      seen.add(deal)
      const tape = choices[deal], receipt = verify({ deal, choices: tape, complete: true })
      if (!equal(receipt, audit.checked[deal])) throw Error('Receipt mismatch at deal ' + deal)
      const [corp, runner] = spec.pairs[deal % spec.pairs.length]
      const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
        corp.format === runner.format ? corp.format : undefined,
        { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
      const history = new RunHistory(), memory: Record<Side, Memory> = { corp: {}, runner: {} }
      const prev: Partial<Record<Side, number[]>> = {}, prevFull: typeof prev = {}
      const links = { corp: new TurnLinks(), runner: new TurnLinks() }
      let steps = 0
      for (const choice of tape) {
        const side = game.actingSeat, v = game.project(side), list = side === 'corp' ? runner.cards : corp.cards
        const window = game.transcript.eventWindow(side)
        const retained = links[side].observe(window)
        const compact = policyObservation(v, list, prev[side], spec, history)
        const x = observeDecision(v, 'hard', memory[side], list)
        const full = encode(v, list, memory[side], prevFull[side])
        prev[side] = (compact.historyActions ?? compact.actions)[choice]
        prevFull[side] = full.actions[choice]
        rememberAction(x, v.actions[choice], memory[side])
        if (v.actions.length > 1) {
          result.menus++
          result.options += v.actions.length
          const a = ties('compact9', v.actions, compact), b = ties('full2', v.actions, full)
          if (a.effective.length || b.effective.length) {
            const status = statuses({ actions: v.actions, events: window.events }, physical(v, compact, full), retained)
            for (const [slot, s] of status.bySlot)
              if (s.spent !== full.board[slot - 1][18]) throw Error('Full status mismatch')
            count(result.compact9, 'compact9', v, choice, compact, status, a, b.effective)
            count(result.full2, 'full2', v, choice, full, status, b, a.effective)
          }
        }
        game.apply(side, v.actions[choice].key)
        steps += 1 + forcedPasses(game, steps + 1, true).passes
      }
      if (game.winner !== receipt.winner || steps !== receipt.steps) throw Error('Replay drift at deal ' + deal)
      result.games++
      result.steps += steps
      result.observations += tape.length
    }
  }
  console.log(JSON.stringify(result, null, 2))
}

if (import.meta.main) main()
