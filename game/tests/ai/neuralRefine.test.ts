import assert from 'node:assert/strict'
import test from 'node:test'
import { observeDecision } from '../../ai/memory.ts'
import { leaves } from '../../bench/neural/refine.ts'
import { drawWorlds } from '../../bench/neural/resample.ts'
import { trainingBranch, worlds } from '../../bench/neural/worlds.ts'
import { inspectLinks, RunHistory, words } from '../../bench/rust/tensor.ts'
import { deckCopies } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import type { Side } from '../../types.ts'

const corp = library['spar-weyland'], runner = library.docklands

// Both full lists are in circulation. Scoring wins immediately, but drawing
// three cards when there are only two left in R&D loses immediately.
function position(side: Side, advancement: number, manual = false) {
  const rd = deckCopies(corp.cards), stack = deckCopies(runner.cards)
  function take(id: string) {
    assert.ok(rd.includes(id))
    return rd.splice(rd.indexOf(id), 1)[0]
  }
  const puzzle: Puzzle = {
    id: 'refine', title: '', side, difficulty: 1, art: '', hints: ['', ''], insight: '',
    target: { kind: 'points' }, clicks: 1,
    servers: [{ id: 'remote1', ice: [], root: [{ id: take('off_the_books'), counters: { advancement } }] }],
    corp: {
      identity: corp.identity, credits: 5, scored: [take('off_the_books'), take('send_a_message')],
      hand: [take('sprint'), take('hedge_fund')], deck: [take('tithe'), take('ballista')], discard: rd,
    },
    runner: { identity: runner.identity, credits: 5, hand: stack.splice(0, 3), deck: stack },
  }
  const timing = manual ? { corp: { manualWindows: true }, runner: { manualWindows: true } } : undefined
  const g = new Match('refine', corp, runner, undefined, { position: puzzle, restore() {} }, false, undefined, timing)
  if (manual) {
    for (const seat of [side, side === 'corp' ? 'runner' as const : 'corp' as const]) {
      assert.equal(g.actingSeat, seat)
      const response = g.project(seat)
      assert.equal(response.phase, 'response')
      g.apply(seat, response.actions.find(a => a.kind === 'continue')!.key)
    }
    assert.equal(g.project(side).phase, 'action')
  }
  const list = side === 'corp' ? runner.cards : corp.cards
  const x = observeDecision(g.project(side), 2, { beliefWeight: 0.31 }, list)
  const samples = worlds(x, list, 3)
  assert.equal(samples.length, 3)
  return { x, samples, actions: x.v.actions, g }
}

const probe: Parameters<typeof leaves>[3] = (view, list, memory, previous) => {
  const rival = view.side === 'corp' ? 'runner' : 'corp'
  assert.deepEqual(list, rival === 'corp' ? corp.cards : runner.cards)
  assert.deepEqual(view.decklist, rival === 'corp' ? runner.cards : corp.cards)
  assert.ok(view[rival].hand.every(f => !f.id))
  return {
    actions: view.actions.map((_, index) => [index]),
    pack() {
      assert.ok(view.actions.length >= 1)
      return JSON.stringify([view.phase, previous, memory.beliefWeight, memory.runs?.remote1])
    },
  }
}

test('Paired search signs terminal results for the root seat and resolves moves by intent', () => {
  const { x, samples, actions } = position('corp', 3)
  const score = actions.find(a => a.kind === 'score')!
  const sprint = actions.find(a => a.id === 'sprint')!
  const before = structuredClone(x.m)
  assert.deepEqual(leaves(x, samples, [{ ...score, key: 'stale' }, sprint], probe),
    { pairs: [[1, -1], [1, -1], [1, -1]], rejected: 0 })
  assert.deepEqual(x.m, before)
  const invalid = { ...samples[0], puzzle: { ...samples[0].puzzle, clicks: 2 } }
  assert.deepEqual(leaves(x, [invalid, samples[1]], [sprint, score], probe),
    { pairs: [[-1, 1]], rejected: 1 })
  assert.deepEqual(leaves(x, samples, [score, { ...sprint, id: 'unavailable' }], probe),
    { pairs: [], rejected: 3 })
  const sample = samples[0]
  const unregistered = { ...sample, info: { ...sample.info, evidence: { ...sample.info.evidence, registered: undefined } } }
  assert.deepEqual(leaves(x, [unregistered], [score, sprint], () => assert.fail('Unregistered leaf')),
    { pairs: [], rejected: 1 })
})

test('Advance stops at the scoring choice, credit forces end of turn and gives the Runner fresh history', () => {
  const { x, samples, actions } = position('corp', 2)
  const advance = actions.find(a => a.kind === 'advance')!
  const credit = actions.find(a => a.kind === 'credit')!
  const result = leaves(x, samples, [advance, credit], probe)
  assert.deepEqual(result, { rejected: 0, pairs: samples.map(() => [
    { same: true, row: JSON.stringify(['action', [actions.indexOf(advance)], 0.31, null]) },
    { same: false, row: JSON.stringify(['action', null, null, null]) },
  ]) })
})

test('A run keeps the Runner’s history private and a forced Corp prompt updates only Corp history', () => {
  const { x, samples, actions, g } = position('runner', 2)
  const run = actions.find(a => a.kind === 'run' && a.server === 'remote1')!
  const credit = actions.find(a => a.kind === 'credit')!
  const result = leaves(x, samples, [run, credit], probe)
  assert.deepEqual(result, { rejected: 0, pairs: samples.map(() => [
    { same: true, row: JSON.stringify(['movement', [actions.indexOf(run)], 0.31, 1]) },
    { same: false, forced: [JSON.stringify(['start-window', null, null, null])],
      row: JSON.stringify(['action', [0], null, null]) },
  ]) })
  assert.equal(x.m.runs?.remote1, undefined)
  g.corp.hand.reverse()
  g.corp.deck.reverse()
  g.runner.deck.reverse()
  const next = observeDecision(g.project('runner'), 2, { beliefWeight: 0.31 }, corp.cards)
  const hand: typeof probe = (v, list, m, prev) => ({
    ...probe(v, list, m, prev), pack: () => JSON.stringify(v[v.side].hand.map(f => f.id)),
  })
  assert.deepEqual(leaves(next, worlds(next, corp.cards, 3), [run, credit], hand),
    leaves(x, samples, [run, credit], hand))
})

test('Equal and weighted proposals share the same keyed draws without replacement', () => {
  const uniform = Object.freeze(Array<number>(12).fill(0))
  const key = '19/runner/7'
  const order = drawWorlds(uniform, uniform.length, key)
  assert.notDeepEqual(drawWorlds(uniform, uniform.length, '19/runner/8'), order)
  // Boost the last proposal. The other proposals must retain their paired
  // order, and even an overwhelming weight can only buy one slot.
  const last = order.at(-1)!
  const weighted = Object.freeze(uniform.map((_, i) => i === last ? 1000 : 0))
  const promoted = [last, ...order.slice(0, -1)]
  for (const [weights, expected] of [[uniform, order], [weighted, promoted]] as const) {
    const selected = drawWorlds(weights, 5, key)
    assert.deepEqual(selected, expected.slice(0, 5))
    assert.equal(new Set(selected).size, 5)
    assert.deepEqual(drawWorlds(weights, weights.length, key), expected)
    assert.deepEqual(drawWorlds(weights.map(w => w - 5000), 5, key), selected)
    assert.deepEqual(drawWorlds(weights, 5, key), selected)
    assert.deepEqual([...expected].sort((a, b) => a - b), uniform.map((_, i) => i))
  }
})

test('Compact search restores passed timing and keeps each hypothetical Runner history private', () => {
  const { x, samples, actions } = position('runner', 2, true)
  const run = actions.find(a => a.kind === 'run' && a.server === 'remote1')!
  const credit = actions.find(a => a.kind === 'credit')!
  const live = new RunHistory()
  inspectLinks({ ...x.v, turn: x.v.turn - 2 }, corp.cards, undefined, live)
  const before = inspectLinks(x.v, corp.cards, undefined, live)
  const noFull = () => assert.fail('Compact search used a full-v2 row')
  const result = leaves(x, samples, [run, credit], noFull, live)
  assert.equal(result.rejected, 0)
  assert.deepEqual(result.pairs, leaves(x, samples, [credit, run], noFull, live).pairs.map(([a, b]) => [b, a]))
  assert.deepEqual(inspectLinks(x.v, corp.cards, undefined, live), before)
  const start = trainingBranch(x, samples[0], true)!
  assert.equal(start.synthetic.phase, 'action')
  assert.deepEqual(start.g.manualWindows, { corp: true, runner: true })
  const copy = live.branch(x.v, start.synthetic)
  const root = inspectLinks(start.synthetic, corp.cards, undefined, copy)
  assert.equal(root.row.board.find(b => b[1] === 16)![17], 2)
  const action = start.resolve(run)!
  const previous = root.base.actions[start.synthetic.actions.indexOf(action)]
  start.g.apply('runner', action.key)
  // No mandatory Continue between the root and this choice may enter the GRU.
  let passes = 0
  while (passes < 32) {
    const side = start.g.actingSeat, v = start.g.project(side)
    if (v.actions.length !== 1 || v.actions[0].kind !== 'continue') break
    start.g.apply(side, v.actions[0].key)
    passes++
  }
  assert.ok(passes > 0)
  assert.equal(start.g.actingSeat, 'runner')
  const next = inspectLinks(start.g.project('runner'), corp.cards, previous, copy)
  assert.ok(next.row.actions.length > 1)
  assert.deepEqual(result.pairs[0][0], { same: true, row: Buffer.from(words(next.row).buffer).toString('base64') })
})

test('Reject invalid proposal weights and budgets instead of silently shrinking the search', () => {
  for (const n of [0, -1, 1.5, 3, NaN, Infinity])
    assert.throws(() => drawWorlds([0, 0], n, 'deal'), /Invalid joint proposal/)
  for (const weight of [NaN, Infinity, -Infinity])
    assert.throws(() => drawWorlds([0, weight], 1, 'deal'), /Invalid joint proposal/)
})

test('Both moves see the same sampled HQ and mandatory draw under either selection method', () => {
  const { x, actions } = position('runner', 2)
  const credit = actions.find(a => a.kind === 'credit')!
  const draw = actions.find(a => a.kind === 'draw')!
  const pool = worlds(x, corp.cards, 12)
  const hand: typeof probe = (v, list, m, prev) => ({
    ...probe(v, list, m, prev), pack: () => JSON.stringify(v[v.side].hand.map(f => f.id)),
  })
  const before = structuredClone(x.m)
  for (const weights of [pool.map(() => 0), pool.map((_, i) => -i)]) {
    const chosen = drawWorlds(weights, 4, '11/runner/5').map(i => pool[i])
    assert.equal(new Set(chosen.map(w => w.seed)).size, 4)
    const expected = chosen.map(({ puzzle }) => {
      const row = JSON.stringify([...puzzle.corp.hand!, puzzle.corp.deck![0]])
      const forced = [JSON.stringify(puzzle.corp.hand!)]
      return [{ same: false, forced, row }, { same: false, forced, row }]
    })
    assert.deepEqual(leaves(x, chosen, [draw, credit], hand), { pairs: expected, rejected: 0 })
    assert.deepEqual(leaves(x, chosen, [credit, draw], hand), { pairs: expected, rejected: 0 })
  }
  assert.deepEqual(x.m, before)
})
