/** Compare compact 9, 10 and 11 on an independently verified compact 9 tape.
 * bun bench/neural/history_equivalence.ts WORKLOAD.json [games start stride]
 * Keep actual Runner events. Remove the projected history and every old
 * event from the alternate observer, including on skipped Continues. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { Match } from '../../engine.ts'
import type { Action, Face, Side, View } from '../../types.ts'
import { auditor, type Workload } from '../rust/audit.ts'
import { auditObservation, auditPacker, forcedPasses, policyObservation, RunHistory, validProfile, words, type PolicyProfile } from '../rust/tensor.ts'
import { category, perturb } from './choice_equivalence.ts'
import { partition, permutation } from './choice_order.ts'

type Source = Parameters<RunHistory['afterStep']>[0]

export class HistoryPair extends RunHistory {
  readonly delta = new RunHistory(true)
  private cursor = 0
  steps = 0
  empty = 0
  trimmed = 0
  starts = 0
  successes = 0

  constructor() { super(true) }

  override afterStep(game: Source) {
    const { eventCount, events } = game.transcript.eventWindow('runner')
    assert(eventCount !== undefined, 'Missing Runner event count')
    const n = eventCount - this.cursor
    assert(Number.isSafeInteger(n) && n >= 0 && n <= events.length, 'Missing Runner events')
    const recent = events.slice(events.length - n).map(e => ({ ...e, at: 0, offset: undefined }))
    super.afterStep(game)
    this.delta.afterStep({ transcript: { eventWindow(side) {
      assert.equal(side, 'runner')
      return { events: recent, eventCount }
    } } })
    this.cursor = eventCount
    this.steps++
    this.empty += +(n === 0)
    this.trimmed += +(n < events.length)
    for (const e of recent) {
      this.starts += +(e.kind === 'run' && !!e.start)
      this.successes += +(e.kind === 'successfulRun')
    }
  }
}

// Detect even a conditional read of the wire key or projected log. Only the
// engine dispatches by key. Policy inputs and the independent verifier use
// structured choices, seat events and the remapped index of the chosen action.
function forbid<T extends object>(value: T, fields: readonly (keyof T)[]) {
  for (const key of fields) Object.defineProperty(value, key, {
    enumerable: true, // Catch incidental reads by a view or action spread too.
    get() { throw Error('Read presentation field ' + String(key)) },
  })
  return value
}

export function blindMenu(changed: View, order: number[]): View {
  const actions = order.map(i => forbid({ ...changed.actions[i] }, [
    'key', 'label', 'labelMessage', 'message', 'triggerText', 'triggerMessage', 'costExplanation',
  ]))
  return forbid({ ...changed, actions }, ['log', 'logCount', 'logMessages', 'events', 'prompt', 'promptMessage'])
}

function observer(profile: PolicyProfile, history = new RunHistory(), encode = policyObservation) {
  const prior: Partial<Record<Side, number[]>> = {}
  return (view: View, list: Record<string, number>, pick: number) => {
    const row = encode(view, list, prior[view.side], profile, history)
    assert(row.historyActions?.[pick])
    prior[view.side] = row.historyActions[pick]
    return row
  }
}

// Diagnostic only. Before a seeded draw, put each distinguishable action
// and its remembered row in a stable slot. Return indices so only the engine
// needs to know the wire keys. Equal rows can still refer to distinct copies.
function stableSlots(actions: number[][], memory: number[][], links?: number[][]) {
  const compare = (rows: number[][], i: number, j: number) => {
    const a = rows[i], b = rows[j]
    for (let col = 0; col < a.length; col++) if (a[col] !== b[col]) return a[col] - b[col]
    return 0
  }
  return actions.map((_, i) => i).sort((i, j) =>
    compare(actions, i, j) || compare(memory, i, j) || (links ? compare(links, i, j) : 0))
}

// Only on exact ties, resolve typed links to the local positions visible
// to the acting seat. Never compare the actual opaque IDs or feed an ID
// into the network. A missing reference does not identify a hidden card.
function visibleLinks(v: View) {
  const position = new Map<string, number>()
  function visit(f: Face) {
    if (position.has(f.uid)) return
    position.set(f.uid, position.size + 1)
    f.hosted?.forEach(visit)
  }
  for (const p of [v.corp, v.runner]) {
    visit(p.identity)
    for (const pile of [p.hand, p.discard, p.scored, p.other]) pile.forEach(visit)
  }
  v.rig.forEach(visit)
  for (const s of v.servers) {
    s.ice.forEach(visit)
    s.root.forEach(visit)
  }
  if (v.focus) visit(v.focus)
  const slot = (id?: string) => id ? position.get(id) ?? 0 : 0
  return v.actions.map((a: Action) => [a.card, a.target, a.triggerSubject, a.accessUid].map(slot))
}

function compare(path: string, games = 16, start = 7, stride = 17) {
  assert(path.endsWith('.json'))
  const read = (suffix: string) => JSON.parse(readFileSync(path.slice(0, -5) + suffix + '.json', 'utf8'))
  const spec: Workload = read('')
  assert(validProfile(spec) && spec.current_links && spec.forced_passes && !spec.structured_runs && !spec.linked_choices)
  assert([games, start, stride].every(Number.isSafeInteger) && games > 0 && games <= spec.games &&
    start >= 0 && start < spec.games && stride > 0 && stride <= spec.games)
  const choices: number[][] = read('.choices'), checks = read('.audit').checked
  const verify = auditor(spec, 'reference')
  const profiles = [spec, { ...spec, structured_runs: true }, { ...spec, linked_choices: true }]
  const digests = profiles.map(() => createHash('sha256'))
  const stats = { games, decisions: 0, passes: 0, empty: 0, trimmed: 0, starts: 0, successes: 0,
    unresolvedSlots: [0, 0, 0], unresolvedSelection: [0, 0, 0],
    swappedKinds: profiles.map(() => ({ copies: 0, wording: 0, structured: 0, repeated: 0 })),
    cached: 0, ambiguous: [0, 0, 0], swappedSlots: [0, 0, 0], swappedSelection: [0, 0, 0],
    moved: [0, 0, 0], movedSelected: [0, 0, 0], serverChanges: 0, ordinalChanges: 0 }
  const sampled = new Set<number>()
  for (let i = 0; i < games; i++) {
    const deal = (start + i * stride) % spec.games
    assert(!sampled.has(deal), 'Repeated deal')
    sampled.add(deal)
    const tape = choices[deal]
    const receipt = verify({ deal, choices: tape, complete: true })
    assert.deepEqual(receipt, checks[deal])
    const [corp, runner] = spec.pairs[deal % spec.pairs.length]
    const game = new Match(spec.seed + '/' + deal, corp, runner, undefined, undefined, false,
      corp.format === runner.format ? corp.format : undefined,
      { corp: { manualWindows: true }, runner: { manualWindows: true } }, 'headless')
    const histories = new HistoryPair()
    const normal = profiles.map(p => observer(p, p.structured_runs ? histories : undefined))
    const alternate = profiles.map(p => observer(p, p.structured_runs ? histories.delta : undefined))
    const audit = observer(spec, new RunHistory(), auditObservation)
    const packers = { corp: auditPacker(runner.cards, spec, new RunHistory()),
      runner: auditPacker(corp.cards, spec, new RunHistory()) }
    const last: Partial<Record<Side, number[]>> = {}
    const registrations: Partial<Record<Side, View['decklist']>> = {}
    let next: View | undefined
    for (const choice of tape) {
      const side = game.actingSeat, v: View = next ?? game.project(side)
      const list = side === 'corp' ? runner.cards : corp.cards
      const clean = normal[0](v, list, choice), changed = perturb(v)
      for (const [k, project] of normal.entries()) {
        const row = k === 0 ? clean : project(v, list, choice)
        const memory = row.historyActions!
        // Compact 9 and 10 rank unresolved answers before linking. Compact 11
        // ranks after linking. Keep the printed order only within ties.
        const groups = partition(v.actions, k === 2 ? row.actions : memory)
        const order = permutation(v.actions.length, groups)
        const pick = order.indexOf(choice)
        const hidden = blindMenu(changed, order)
        const moved = alternate[k](hidden, list, pick)
        const at = 'profile ' + (9 + k) + ', deal ' + deal + ', step ' + histories.steps
        if (k === 0) {
          assert.deepEqual(audit(hidden, list, pick), moved, at)
          // Exercise the actual verifier as well as the uncached projection.
          // A restored action address must feed the next decision on this seat.
          const { packed, selected } = packers[side](hidden, last[side], pick)
          assert.deepEqual(packed, words(moved), at)
          assert.deepEqual(selected, moved.historyActions![pick], at)
          last[side] = selected
          if (hidden.decklist && Object.isFrozen(hidden.decklist)) {
            stats.cached += +(registrations[side] === hidden.decklist)
            registrations[side] = hidden.decklist
          }
        }
        assert.deepEqual(moved.state, row.state, at)
        assert.deepEqual(moved.board, row.board, at)
        assert.deepEqual(moved.actions, order.map(j => row.actions[j]), at)
        assert.deepEqual(moved.historyActions, order.map(j => memory[j]), at)
        const original = stableSlots(row.actions, memory)
        const shuffled = stableSlots(moved.actions, moved.historyActions!)
        let ambiguous = false
        for (const [slot, before] of original.entries()) {
          const after = order[shuffled[slot]]
          if (before === after) continue
          // All possible draws now map to the same row. Count any residual
          // differences in engine identity separately, even within a tie.
          assert.deepEqual(row.actions[before], row.actions[after], at)
          assert.deepEqual(memory[before], memory[after], at)
          // Classify only after comparing. No engine handles or text are
          // used to sort, and neither is exported.
          stats.swappedKinds[k][category([v.actions[before], v.actions[after]])]++
          stats.swappedSlots[k]++
          stats.swappedSelection[k] += +(before === choice)
          ambiguous = true
        }
        if (ambiguous) {
          stats.ambiguous[k]++
          const stable = stableSlots(row.actions, memory, visibleLinks(v))
          const permuted = stableSlots(moved.actions, moved.historyActions!, visibleLinks(hidden))
          for (const [slot, before] of stable.entries()) {
            const after = order[permuted[slot]]
            if (before === after) continue
            assert.deepEqual(row.actions[before], row.actions[after], at)
            assert.deepEqual(memory[before], memory[after], at)
            stats.unresolvedSlots[k]++
            stats.unresolvedSelection[k] += +(choice === before)
          }
        }
        digests[k].update(JSON.stringify([deal, histories.steps, side, choice, row.state, row.board, row.actions, memory]) + '\n')
        stats.moved[k] += +order.some((j, index) => j !== index)
        stats.movedSelected[k] += +(pick !== choice)
        if (k === 1) stats.serverChanges += +row.board.some((r, index) => r[1] === 14 &&
          (r[16] !== clean.board[index][16] || r[17] !== clean.board[index][17]))
        if (k === 2) stats.ordinalChanges += +memory.some((a, j) => a[21] !== clean.historyActions![j][21])
      }
      game.apply(side, v.actions[choice].key)
      histories.afterStep(game)
      const skip = forcedPasses(game, histories.steps, true, histories)
      next = skip.view
      stats.passes += skip.passes
    }
    assert.equal(histories.steps, receipt.steps)
    assert.equal(game.winner, receipt.winner)
    stats.decisions += tape.length
    for (const key of ['trimmed', 'empty', 'starts', 'successes'] as const) stats[key] += histories[key]
  }
  return { ...stats, compact9: digests[0].digest('hex'), compact10: digests[1].digest('hex'), compact11: digests[2].digest('hex') }
}

if (import.meta.main) console.log(JSON.stringify(compare(process.argv[2], ...process.argv.slice(3).map(Number))))
