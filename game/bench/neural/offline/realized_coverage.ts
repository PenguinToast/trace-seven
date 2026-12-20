/** E652. Which registered designs reached a decision or entered play in E638?
 * From game/ run bun bench/neural/offline/realized_coverage.ts .neural/seat-e638
 * Each cell counts distinct games. A menu with six copies or install targets
 * is one opportunity, as are repeated offers in the same game. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { cardLegality, cards, type Deck } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import type { Action, Side, View } from '../../../types.ts'
import { auditor, type Workload } from '../../rust/audit.ts'
import { forcedPasses, RunHistory } from '../../rust/tensor.ts'

// E638 split A then B, each round's workload, accepted choices and audit.
const inputs = 'c1186d17469cd83108756c3a01e0d47d3ccec09757140e986c4bdf5a7fd58f3b'
const seats = ['corp', 'runner'] as const
const fields = ['registered', 'hand', 'offered', 'selected', 'forcedPlay', 'played', 'installed',
  'entered', 'enteredWithoutSelection', 'rezOffered', 'rezSelected', 'scoreOffered', 'scoreSelected',
  'abilityOffered', 'abilitySelected', 'abilityEvent', 'subroutineEvent', 'scored', 'stolen'] as const
type Field = typeof fields[number]
type Counts = Record<Field, number>

function counters() {
  return Object.fromEntries(fields.map(k => [k, 0])) as Counts
}

/** Own-hand sightings require a policy observation by that seat. The two
 * seat event cursors are used only after the game actions have been fixed.
 * A linked event is evidence of a source, not a count of its invocations. */
export class Exposure extends RunHistory {
  readonly seen = Object.fromEntries(fields.map(k => [k, new Set<string>()])) as Record<Field, Set<string>>
  private cursor = { corp: 0, runner: 0 }
  voluntary = 0
  steps = 0

  constructor(pair: [Deck, Deck]) {
    super()
    for (const deck of pair) {
      this.seen.registered.add(deck.identity)
      for (const [id, n] of Object.entries(deck.cards)) if (n > 0) this.seen.registered.add(id)
    }
  }

  menu(side: Side, hand: readonly { id?: string }[], actions: readonly Pick<Action, 'kind' | 'id'>[], choice: number) {
    for (const f of hand) if (f.id) this.seen.hand.add(f.id)
    if (actions.length === 1) {
      const a = actions[0]
      if (a.kind === 'play' && a.id) this.seen.forcedPlay.add(a.id)
      return
    }
    this.voluntary++
    for (let i = 0; i < actions.length; i++) {
      const { kind, id } = actions[i]
      if (kind === 'play') {
        assert(id && cards[id]?.side === side, 'Missing own play design')
        this.seen.offered.add(id)
        if (choice === i) this.seen.selected.add(id)
      } else if (id && (kind === 'rez' || kind === 'score' || kind === 'ability')) {
        this.seen[`${kind}Offered`].add(id)
        if (choice === i) this.seen[`${kind}Selected`].add(id)
      }
    }
  }

  override afterStep(game: Parameters<RunHistory['afterStep']>[0]) {
    this.steps++
    for (const side of seats) {
      const { eventCount, events } = game.transcript.eventWindow(side)
      assert(eventCount !== undefined, 'Missing seat event cursor')
      const n = eventCount - this.cursor[side]
      assert(n >= 0 && n <= events.length, 'Gap in seat events')
      this.cursor[side] = eventCount
      for (let i = events.length - n; i < events.length; i++) {
        const e = events[i]
        if (e.kind === 'play' || e.kind === 'install') {
          if (e.side === side && e.id) {
            this.seen[e.kind === 'play' ? 'played' : 'installed'].add(e.id)
            this.seen.entered.add(e.id)
          }
        } else if (e.kind === 'score' || e.kind === 'steal') this.seen[e.kind === 'score' ? 'scored' : 'stolen'].add(e.id)
        if (e.action?.kind === 'ability' || e.action?.kind === 'subroutine')
          this.seen[`${e.action.kind}Event`].add(e.action.id)
      }
    }
  }

  finish() {
    for (const id of this.seen.entered)
      if (!this.seen.selected.has(id)) this.seen.enteredWithoutSelection.add(id)
    return this.seen
  }
}

export function group() {
  return { games: 0, steps: 0, voluntary: 0, forcedPasses: 0, singletons: 0,
    designs: Object.fromEntries(Object.keys(cards).map(id => [id, counters()])) }
}

type Group = ReturnType<typeof group>
function add(g: Group, trace: Exposure, passes: number) {
  g.games++
  g.steps += trace.steps
  g.voluntary += trace.voluntary
  g.forcedPasses += passes
  g.singletons += trace.steps - passes - trace.voluntary
  const seen = trace.finish()
  for (const key of fields) for (const id of seen[key]) {
    assert(cards[id], 'Unknown design ' + id)
    g.designs[id][key]++
  }
}

export function summarize({ designs, ...totals }: Group) {
  const available = Object.values(cards).filter(c => designs[c.id].registered)
  function count(side: Side, kind: 'identity' | 'other' | 'banned') {
    const rows = available.filter(c => c.side === side && (kind === 'identity' ? c.type === 'identity'
      : c.type !== 'identity' && (kind === 'other' || cardLegality(c, 'standard') === 'banned'))).map(c => designs[c.id])
    const result = counters()
    for (const k of fields) result[k] = rows.filter(r => r[k] > 0).length
    return { ...result, offeredUnderTen: rows.filter(r => r.offered < 10).length,
      offeredNeverSelected: rows.filter(r => r.offered && !r.selected).length,
      selectedUnderTen: rows.filter(r => r.selected < 10).length }
  }
  return { ...totals, coverage: Object.fromEntries(seats.map(s =>
    [s, { identities: count(s, 'identity'), other: count(s, 'other'), banned: count(s, 'banned') }])), designs }
}

type Receipt = ReturnType<ReturnType<typeof auditor>>
export function replay(spec: Workload, choices: number[][], checked: Receipt[], groups: Record<string, Group>) {
  assert(spec.forced_passes && spec.games === spec.pairs.length && choices.length === spec.games &&
    checked.length === spec.games, 'Incomplete rotation')
  const verify = auditor(spec)
  for (let deal = 0; deal < spec.games; deal++) {
    const tape = choices[deal]
    const receipt = verify({ deal, choices: tape, complete: true })
    assert.deepEqual(receipt, checked[deal], 'Changed receipt ' + spec.seed + '/' + deal)
    const pair = spec.pairs[deal], [corp, runner] = pair
    assert.equal(corp.format, runner.format)
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format, { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
    const trace = new Exposure(pair)
    let next: View | undefined, passes = 0
    for (const choice of tape) {
      const side = game.actingSeat, v: View = next ?? game.project(side)
      trace.menu(side, v[side].hand, v.actions, choice)
      game.apply(side, v.actions[choice].key)
      trace.afterStep(game)
      const skip = forcedPasses(game, trace.steps, true, trace)
      passes += skip.passes
      next = skip.view
    }
    assert.equal(game.winner, receipt.winner)
    assert.equal(trace.steps, receipt.steps)
    assert.equal(passes, receipt.passes)
    for (const name of ['all', corp.format]) add(groups[name] ??= group(), trace, passes)
  }
}

export function measure(root: string, mode: 'dense' | 'aligned' | 'split', expected: string, only?: number) {
  const hash = createHash('sha256'), groups: Record<string, Group> = {}
  let index = 0
  for (const arm of ['a-' + mode, 'b-' + mode]) for (const round of ['0000', '0001', '0002']) {
    function read(suffix: string) {
      const data = readFileSync(join(root, arm, round + suffix + '.json'))
      hash.update(data)
      return JSON.parse(data.toString('utf8'))
    }
    const spec = read(''), choices = read('.choices'), audit = read('.audit')
    assert(spec.games === 432 && !audit.replayed.length && !audit.disputed.length)
    if (only !== undefined && index++ !== only) continue
    replay(spec, choices, audit.checked, groups)
    console.error(arm, round, groups.all.games, groups.all.steps, groups.all.voluntary)
  }
  assert.equal(hash.digest('hex'), expected, 'Different training inputs')
  assert.equal(groups.all.games, only === undefined ? 2592 : 432)
  return groups
}

function main(root: string) {
  const groups = measure(root, 'split', inputs)
  assert.equal(groups.all.games, 2592)
  assert.equal(groups.all.steps, 2161549)
  assert.equal(groups.all.voluntary, 1028359)
  const report = Object.fromEntries(Object.entries(groups).map(([key, g]) => [key, summarize(g)]))
  console.log(JSON.stringify({ inputs, ...report }))
}

if (import.meta.main) main(process.argv[2])
