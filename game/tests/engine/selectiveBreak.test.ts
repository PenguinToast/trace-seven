import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { InvalidBreak } from '../../engine/breakers.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'
import type { Action, Side } from '../../types.ts'

function position(ice: string, rig: Slot[], shackleton = false) {
  const start = findPuzzle('pressure-test')!
  const p: Puzzle = {
    ...start,
    clicks: 3,
    rig,
    servers: [{ id: 'hq', ice: [ice], root: shackleton ? [{ id: 'shackleton_grid', rezzed: true }] : [] }],
    runner: { ...start.runner, credits: shackleton ? 1 : 10 },
  }
  const { corp, runner } = puzzleDecks(p)
  const g = new Match('selective-break', corp, runner, undefined, p)
  if (shackleton) {
    g.apply('corp', 'stop/encounter-ice/able')
    g.apply('runner', key(g, (a) => a.kind === 'play' && a.id === 'overclock'))
    g.apply('runner', key(g, (a) => a.label === 'HQ'))
  } else g.apply('runner', key(g, (a) => a.kind === 'run' && a.server === 'hq'))
  assert.equal(g.project('runner').phase, 'encounter-ice')
  return g
}

function key(g: Match, match: (a: Action) => boolean, side: Side = 'runner') {
  const a = g.project(side).actions.find(match)
  assert.ok(a)
  return a.key
}

function select(g: Match, subs: number[], id?: string) {
  const a = g.project('runner').actions.find((a) => a.breakQuote && (!id || a.id === id))!
  return g.record('runner', a.key, { breakPlan: { ice: a.breakQuote!.ice, subs } })
}

test('Partial break spends each boost separately and replays duplicate targets across Corp reactions', () => {
  const start = () => position('pharos', ['cleaver'], true)
  const g = start()
  const v = g.project('runner')
  assert.ok(!v.actions.some((a) => a.dynamic === 'auto-pump-and-break'))
  const a = v.actions.find((o) => o.breakQuote)!
  assert.equal(a.breakQuote!.max, 2)
  assert.deepEqual(breakCost(a.breakQuote!, 2), { credits: 5, clicks: 0 })
  for (const invalid of [[], [3], [1, 1], [0, 1, 2]])
    assert.throws(() => select(g, invalid), InvalidBreak)
  assert.throws(() => g.record('runner', a.key, { breakPlan: { ice: 'other', subs: [0] } }), InvalidBreak)
  assert.deepEqual(g.project('runner'), v)
  const input = select(g, [1, 2])
  const restored = start()
  restored.restoreMenu(restored.menu().reverse())
  restored.resume('runner', input)
  for (const credits of [3, 1, 0]) {
    assert.equal(g.project('runner').run!.credits, credits)
    assert.match(g.project('corp').prompt!, /meat damage/)
    restored.resume('corp', g.record('corp', key(g, (a) => a.label === 'No', 'corp')))
  }
  assert.deepEqual(restored.frame(), g.frame())
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  assert.equal(g.runner.tags, 1)
})

test('Afshar on HQ allows one printed subroutine and one granted by Stick and Poke', () => {
  const g = position('afshar', ['unity', 'stick_and_poke'])
  assert.throws(() => select(g, [1, 2]), InvalidBreak)
  select(g, [0, 2])
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [true, false, true])
  assert.equal(g.runner.credits, 8)
  assert.ok(!g.project('runner').actions.some((a) => a.breakQuote))
})

test('Týr costs a click and grants the Corp a click for every selected subroutine', () => {
  const g = position('tyr', [])
  assert.throws(() => select(g, [0, 1, 2]), InvalidBreak)
  select(g, [0, 2])
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [true, false, true])
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.flags.nextClicks, 2)
})

test('One Endurance activation enables Poison Vial, which trashes itself when empty', () => {
  const g = position('pharos', [
    { id: 'endurance', counters: { power: 4 } },
    { id: 'poison_vial', counters: { power: 1 } },
  ])
  assert.ok(!g.project('runner').actions.some((a) => a.id === 'poison_vial'))
  assert.throws(() => select(g, [0, 1, 2]), InvalidBreak)
  select(g, [0, 2], 'endurance')
  assert.equal(g.rig[0].counters.power, 2)
  select(g, [1], 'poison_vial')
  assert.equal(g.runner.discard[0]?.id, 'poison_vial')
  assert.equal(g.run!.flags.broken, 3)
})

test('Lobisomem must pay the selected credit amount plus one power counter for the whole batch', () => {
  const g = position('pharos', [{ id: 'lobisomem', counters: { power: 1 } }])
  for (let i = 0; i < 2; i++) g.apply('runner', key(g, (a) => a.dynamic === 'pump'))
  const costTwo = key(g, (a) => a.breakQuote?.exact === 2)
  const ice = g.run!.ice!.uid
  assert.throws(() => g.record('runner', costTwo, { breakPlan: { ice, subs: [2] } }), InvalidBreak)
  g.record('runner', costTwo, { breakPlan: { ice, subs: [1, 2] } })
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  assert.equal(g.rig[0].counters.power, 0)
  assert.equal(g.runner.credits, 6)
})

test('Boomerang trashes once and still offers to shuffle a copy back after the run', () => {
  const g = position('pharos', ['boomerang'])
  select(g, [1, 2])
  assert.equal(g.runner.discard[0]?.id, 'boomerang')
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  g.apply('runner', key(g, (a) => a.label.startsWith('Leave')))
  g.apply('runner', key(g, (a) => a.kind === 'select' && a.id === 'boomerang'))
  assert.equal(g.runner.deck[0]?.id, 'boomerang')
})
