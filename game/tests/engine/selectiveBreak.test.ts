import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { InvalidBreak } from '../../engine/breakers.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'
import type { Action, Side } from '../../types.ts'

function position(ice: string, rig: Slot[], { shackleton = false, credits = 10 } = {}) {
  const start = findPuzzle('pressure-test')!
  const p: Puzzle = {
    ...start,
    clicks: 3,
    rig,
    servers: [{ id: 'hq', ice: [ice], root: shackleton ? [{ id: 'shackleton_grid', rezzed: true }] : [] }],
    runner: { ...start.runner, credits },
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

const breaks = (g: Match, side: Side) =>
  g.project(side).events?.flatMap(e => e.kind === 'run' && e.break ? [e.break] : []) ?? []

const boosts = (g: Match, side: Side) =>
  g.project(side).events?.flatMap(e => e.kind === 'run' && e.boost ? [e.boost] : []) ?? []

test('A boost can overshoot ice, but only a compatible breaker crosses its threshold', () => {
  for (const ice of ['karuna', 'pharos']) {
    const g = position(ice, ['carmen', 'cleaver'])
    g.apply('runner', key(g, a => a.id === 'carmen' && a.dynamic === 'pump'))
    const [boost] = boosts(g, 'corp')
    assert.deepEqual([boost.from, boost.to], [2, 5])
    assert.equal(boost.matched, ice === 'karuna' ? 3 : undefined)
  }
})

test('Partial break spends each boost separately and replays duplicate targets across Corp reactions', () => {
  const start = () => position('pharos', ['cleaver'], { shackleton: true, credits: 1 })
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
  for (const [resolved, credits] of [3, 1, 0].entries()) {
    assert.equal(g.project('runner').run!.credits, credits)
    assert.match(g.project('corp').prompt!, /meat damage/)
    assert.deepEqual(boosts(g, 'corp').map(b => b.to), [4, 5].slice(0, resolved))
    assert.deepEqual(breaks(g, 'corp'), [])
    restored.resume('corp', g.record('corp', key(g, (a) => a.label === 'No', 'corp')))
  }
  assert.deepEqual(restored.frame(), g.frame())
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  for (const side of ['corp', 'runner'] as const) {
    assert.deepEqual(breaks(g, side), [{
      source: { id: 'cleaver', uid: a.card },
      ice: { id: 'pharos', uid: a.breakQuote!.ice },
      indices: [1, 2], live: 1, full: false,
    }])
  }
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  assert.equal(g.runner.tags, 1)
})

test('Gold Farmer can interrupt a full break. Both seats see only the subroutine Marjanah broke', () => {
  const g = position('gold_farmer', ['marjanah'], { credits: 4 })
  g.apply('runner', key(g, a => a.dynamic === 'auto-pump-and-break'))
  assert.equal(g.runner.credits, 1)
  for (const side of ['corp', 'runner'] as const) {
    assert.deepEqual(breaks(g, side).map(b => [b.indices, b.live, b.full]), [[[0], 1, false]])
  }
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
  const ice = { id: 'tyr', uid: g.run!.ice!.uid }
  assert.deepEqual(breaks(g, 'corp'), [
    { source: ice, ice, indices: [0], live: 2, full: false },
    { source: ice, ice, indices: [2], live: 1, full: false },
  ])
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
  assert.deepEqual(breaks(g, 'runner').map(b => [b.source.id, b.indices, b.live, b.full]), [
    ['endurance', [0, 2], 1, false],
    ['poison_vial', [1], 0, true],
  ])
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
  const original = g.rig[0].uid
  select(g, [1, 2])
  assert.equal(g.runner.discard[0]?.id, 'boomerang')
  assert.deepEqual(g.run!.subs.map((s) => s.broken), [false, true, true])
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  g.apply('runner', key(g, (a) => a.kind === 'continue'))
  g.apply('runner', key(g, (a) => a.label.startsWith('Leave')))
  g.apply('runner', key(g, (a) => a.kind === 'select' && a.id === 'boomerang'))
  assert.equal(g.runner.deck[0]?.id, 'boomerang')
  assert.notEqual(g.runner.deck[0].uid, original)
  assert.deepEqual(breaks(g, 'corp')[0].source, { id: 'boomerang', uid: original })
})
