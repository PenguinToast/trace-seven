import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { InvalidBreak } from '../../engine/errors.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Slot } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'
import { reopen } from './restore.ts'

const revolver = { id: 'revolver', counters: { power: 3 } }
const audrey = { id: 'audrey_v2', counters: { virus: 2 } }
const actions = (g: Match) => g.project('runner').actions
const full = (a: Action) => a.dynamic === 'auto-pump-and-break'
const power = (a: Action) => a.abilityMode === 'power'
const remaining = (g: Match, id: string) => g.rig.find(p => p.id === id)!.counters
function activate(g: Match, predicate: (a: Action) => boolean) {
  const offer = actions(g).find(predicate)
  assert.ok(offer)
  g.apply('runner', offer.key)
}
function approach(ice: string[], rig: Slot[], credits: number, archived = false) {
  const base = findPuzzle('pressure-test')!
  const puzzle = { ...base, clicks: 4, rig, runner: { ...base.runner, credits },
    servers: [{ id: 'hq', ice, root: [{ id: 'midway_station_grid', rezzed: true }] }],
    ...(archived && { replay: true as const, solutionPool: 8, solutionVersion: 10 }),
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const g = new Match('midway-counter', corp, runner, undefined, puzzle)
  g.apply('runner', 'stop/payment/always')
  activate(g, a => a.kind === 'run' && a.server === 'hq')
  return g
}

test('Midway quotes one credit per Revolver activation and preserves each payment through reopening', () => {
  const start = approach(['rototurret'], [revolver, { id: 'ghost_runner', counters: { credit: 1 } }], 2)
  const all = actions(start).find(full)!
  const selected = actions(start).find(power)!
  const q = selected.breakQuote!
  assert.equal(all.creditCost, 2)
  assert.equal(selected.creditCost, 1)
  assert.deepEqual(breakCost(q, 2), { credits: 2, clicks: 0, breakCounter: { count: 2, type: 'power' } })
  for (const automatic of [false, true]) {
    let g = reopen(start)
    if (automatic) g.apply('runner', all.key)
    else g.apply('runner', selected.key, { breakPlan: { ice: q.ice, subs: [0, 1] } })
    for (const mode of [0, 1]) {
      assert.equal(g.decisionState().choice.choose, 'funding-source')
      g = reopen(g)
      activate(g, a => a.mode === mode)
    }
    assert.equal(g.runner.credits, 1)
    assert.equal(remaining(g, 'revolver').power, 1)
    assert.equal(g.runner.discard.some(p => p.id === 'ghost_runner'), true)
    assert.deepEqual(g.project('corp').events?.flatMap(e => e.kind === 'run' && e.break ? e.break.indices : []), [0, 1])
  }
})

test('A counter quote cannot spend beyond available credits or hide a third payment in the strength boost', () => {
  const g = approach(['tsurugi'], [revolver], 3)
  assert.ok(!actions(g).some(a => full(a) || a.breakQuote))
  activate(g, a => a.dynamic === 'pump')
  const a = actions(g).find(power)!
  const q = a.breakQuote!
  assert.equal(q.max, 1)
  assert.ok(!actions(g).some(full))
  assert.throws(() => g.apply('runner', a.key, { breakPlan: { ice: q.ice, subs: [1, 2] } }), InvalidBreak)
  g.apply('runner', a.key, { breakPlan: { ice: q.ice, subs: [2] } })
  assert.equal(g.runner.credits, 0)
  assert.equal(remaining(g, 'revolver').power, 2)
  assert.ok(!actions(reopen(g)).some(a => full(a) || a.breakCount || a.breakQuote))
})

test('Spending the remaining fee on E3 stops the original plan before spending another counter', () => {
  let g = approach(['tsurugi'], [revolver, 'e3_feedback_implants'], 4)
  activate(g, a => a.dynamic === 'pump')
  const a = actions(g).find(power)!
  const ice = a.breakQuote!.ice
  g.apply('runner', a.key, { breakPlan: { ice, subs: [0, 2] } })
  assert.equal(g.runner.credits, 1)
  g = reopen(g)
  g.apply('runner', actions(g).find(o => o.answer)!.key, { breakPlan: { ice, subs: [1] } })
  assert.equal(g.runner.credits, 0)
  assert.equal(remaining(g, 'revolver').power, 2)
  assert.deepEqual(g.run!.subs.map(s => s.by?.id), ['revolver', 'e3_feedback_implants', undefined, undefined])
  assert.throws(() => g.apply('runner', a.key, { breakPlan: { ice, subs: [2] } }), /stale/)
})

test('Audrey boosts explicitly under Midway, then chooses the virus source for each paid pair', () => {
  let g = approach(['spiderweb'], [audrey, { id: 'hivemind', counters: { virus: 1 } }], 2)
  assert.equal(actions(g).find(a => a.gripPump)?.gripBreak, undefined)
  activate(g, a => !!a.gripPump)
  activate(g, a => a.pickPurpose === 'trash')
  const a = actions(g).find(full)!
  assert.equal(a.creditCost, 2)
  assert.equal(a.breakCounter?.count, 2)
  g.apply('runner', a.key)
  const invalid = reopen(g)
  const current = invalid.decisionState().active.at(-1)!.state as { batch: unknown[] }
  current.batch[1] = current.batch[0]
  assert.throws(() => reopen(invalid), /Invalid breaker progress/)
  for (const id of ['audrey_v2', 'hivemind']) {
    assert.equal(g.decisionState().choice.choose, 'spend-virus-counter')
    g = reopen(g)
    activate(g, a => a.id === id)
  }
  assert.equal(g.runner.credits, 0)
  assert.equal(remaining(g, 'audrey_v2').virus, 1)
  assert.equal(remaining(g, 'hivemind').virus, 0)
  assert.deepEqual(g.project('corp').events?.flatMap(e => e.kind === 'run' && e.break ? [e.break.indices] : []), [[0, 1], [2]])
})

test('Interrupt 0 and Midway charge together even when the base cost is a counter', () => {
  for (const credits of [2, 3]) {
    const bank = { id: 'ghost_runner', counters: { credit: 1 } }
    let g = approach(['rototurret', 'interrupt_0'], credits === 2 ? [revolver] : [revolver, bank], credits)
    activate(g, a => a.kind === 'continue')
    activate(g, a => a.kind === 'continue')
    assert.equal(g.run!.flags.breakTax, 2)
    assert.ok(!actions(g).some(full))
    const a = actions(g).find(power)
    if (credits === 2) {
      assert.equal(a, undefined)
      assert.equal(remaining(g, 'revolver').power, 3)
    } else {
      assert.equal(a!.creditCost, 3)
      g.apply('runner', a!.key)
      g = reopen(g)
      assert.equal(g.project('runner').funding?.cost, 3)
      activate(g, a => a.mode === 0)
      g = reopen(g)
      activate(g, a => a.subIndex === 1)
      assert.equal(g.runner.credits, 0)
      assert.equal(remaining(g, 'ghost_runner').credit, 1)
      assert.equal(remaining(g, 'revolver').power, 2)
      assert.equal(g.run!.subs[1].broken, true)
    }
  }
})

test('Archived Midway offers retain their signed pool-eight prices and actual costs', () => {
  const g = approach(['rototurret'], [revolver], 2, true)
  const a = actions(g).find(full)!
  assert.equal(a.creditCost, 0)
  const saved = reopen(g)
  saved.apply('runner', a.key)
  assert.equal(saved.runner.credits, 0)
  assert.equal(remaining(saved, 'revolver').power, 1)
})
