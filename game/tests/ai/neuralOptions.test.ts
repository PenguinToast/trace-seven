import assert from 'node:assert/strict'
import test from 'node:test'
import { encode } from '../../bench/neural/encode2.ts'
import { options } from '../../bench/neural/options.ts'
import { Match } from '../../engine.ts'
import { canBreak } from '../../engine/breakPlan.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'

function encounter(ice: string, rig: Slot[], credits = 10) {
  const base = findPuzzle('pressure-test')!
  const p: Puzzle = {
    ...base, clicks: 3, rig, runner: { ...base.runner, credits },
    servers: [{ id: 'hq', ice: [ice], root: [] }],
  }
  const { corp, runner } = puzzleDecks(p)
  const g = new Match('neural-options', corp, runner, undefined, p)
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', run.key)
  assert.equal(g.project('runner').phase, 'encounter-ice')
  return g
}

test('A selective break keeps the original menu and pays only for the chosen rows and boost', () => {
  const g = encounter('pharos', ['cleaver'], 6)
  const view = g.project('runner'), original = structuredClone(view)
  const menu = options(view)
  assert.deepEqual(view, original)
  assert.deepEqual(menu.actions.slice(0, view.actions.length), view.actions)
  const picked = menu.actions.slice(view.actions.length)
  // The original full break already covers all three.
  assert.ok(view.actions.some(a => a.dynamic === 'auto-pump-and-break' && a.creditCost === 6))
  assert.deepEqual(picked.map(a => a.plan!.breakPlan!.subs.join()).sort(), ['0', '0,1', '0,2', '1', '1,2', '2'])
  const choice = picked.find(a => a.mode === 6)!
  const encoded = encode(menu, {}, {})
  assert.deepEqual(encoded.actions.slice(0, view.actions.length), encode(view, {}, {}).actions)
  const row = encoded.actions[menu.actions.indexOf(choice)]
  assert.equal(row[5], 5)
  assert.equal(row[8], 2)
  assert.equal(row[9], 4)
  assert.equal(row[21], 1)
  assert.equal(row[27], 0)
  assert.equal(encoded.board[row[3] - 1][1], 15)
  g.apply('runner', choice.key, choice.plan)
  assert.equal(g.runner.credits, 1)
  assert.deepEqual(g.run!.subs.map(s => s.broken), [false, true, true])
  // The only remaining subroutine is the default of the single activation.
  const next = g.project('runner')
  assert.ok(next.actions.some(a => a.breakQuote?.eligible.length === 1))
  assert.equal(options(next).actions.length, next.actions.length)
})

test('Expanding and encoding selective breaks leave presentation and dispatch keys lazy', () => {
  const g = encounter('pharos', ['cleaver'], 6)
  const view = g.project('runner'), expected = encode(options(view), {}, {})
  const { key, label } = view.actions.find(a => a.breakQuote)!
  let presenting = false
  function guard<T extends object>(value: T, fields: (keyof T)[]) {
    for (const field of fields) {
      const original = value[field]
      Object.defineProperty(value, field, {
        enumerable: true,
        get() {
          if (!presenting) throw Error('Unexpected read of ' + String(field))
          return original
        },
      })
    }
  }
  guard(view, ['prompt', 'log', 'events'])
  for (const a of view.actions) guard(a, ['label', 'message', 'key'])
  const menu = options(view)
  assert.deepEqual(encode(menu, {}, {}), expected)
  const choice = menu.actions.find(a => a.plan && a.mode === 6)!
  presenting = true
  assert.equal(choice.label, label + ' [2,3]')
  assert.equal(choice.key, key)
  g.apply('runner', choice.key, choice.plan)
  assert.deepEqual(g.run!.subs.map(s => s.broken), [false, true, true])
})

test('Printed caps, granted rows, exact costs, clicks and counters survive selection', () => {
  const g = encounter('afshar', ['unity', 'stick_and_poke'])
  const pairs = options(g.project('runner')).actions.filter(a => a.plan?.breakPlan?.subs.length === 2)
  assert.deepEqual(pairs.map(a => a.plan!.breakPlan!.subs), [[0, 1], [0, 2]])
  assert.equal(pairs[1].subEffect?.damage, 1)
  assert.equal(pairs[1].subEffect?.end, 'run')
  g.apply('runner', pairs[1].key, pairs[1].plan)
  assert.deepEqual(g.run!.subs.map(s => s.broken), [true, false, true])
  assert.equal(g.runner.credits, 8)

  const h = encounter('tyr', [])
  const bioroid = options(h.project('runner')).actions.find(a => a.plan && a.mode === 5)!
  assert.equal(bioroid.clickCost, 2)
  h.apply('runner', bioroid.key, bioroid.plan)
  assert.equal(h.runner.clicks, 0)
  assert.equal(h.flags.nextClicks, 2)

  const k = encounter('pharos', [{ id: 'lobisomem', counters: { power: 1 } }])
  for (let i = 0; i < 2; i++)
    k.apply('runner', k.project('runner').actions.find(a => a.dynamic === 'pump')!.key)
  const exact = options(k.project('runner')).actions.filter(a => a.plan && a.breakQuote?.exact === 2)
  assert.equal(exact.length, 3)
  assert.ok(exact.every(a => a.plan!.breakPlan!.subs.length === 2))
  k.apply('runner', exact[0].key, exact[0].plan)
  assert.equal(k.rig[0].counters.power, 0)
  assert.equal(k.runner.credits, 6)
})

test('Large variable menus offer bounded, distinct combinations from one through the maximum', () => {
  const view = encounter('tyr', []).project('runner')
  const q = view.actions.find(a => a.breakQuote)!.breakQuote!
  q.eligible = Array.from({ length: 60 }, (_, i) => i)
  q.native = q.eligible.slice(0, 30)
  q.nativeLimit = 1
  q.max = 31
  const extras = options(view).actions.slice(view.actions.length)
  assert.equal(extras.length, 64)
  assert.equal(new Set(extras.map(a => a.mode)).size, 64)
  assert.equal(new Set(extras.map(a => a.breakCount)).size, 31)
  assert.ok(extras.every(a => canBreak(q, a.plan!.breakPlan!.subs)))
})
