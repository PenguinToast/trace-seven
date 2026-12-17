import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { branch } from '../../ai/simulation/position.ts'
import { worlds } from '../../bench/neural/worlds.ts'
import { waitForRun } from '../../bench/neural/planning.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { idOf } from '../../puzzles/types.ts'
import type { Side } from '../../types.ts'
import { exercise, pass } from '../rulings/corpRulingsHelpers.ts'

const corp = decks['starter-corp'], runner = decks['starter-runner']

function opening(side: Side) {
  const g = new Match('open-list-search', corp, runner)
  const m = { corp: {}, runner: {} }
  for (let i = 0; i < 50; i++) {
    const seat = g.actingSeat, v = g.project(seat)
    if (seat === side && v.phase === 'action') return g
    g.apply(seat, choose(v, 2, m[seat]))
  }
  throw Error('No opening action window')
}

test('Route planning saves its turn budget through setup and spends it on a run or last click', () => {
  const v = opening('runner').project('runner')
  const click = v.actions.find(a => a.kind === 'credit')!
  const run = v.actions.find(a => a.kind === 'run')!
  assert.ok(click && run)
  assert.equal(waitForRun(v, click), true)
  assert.equal(waitForRun(v, run), false)
  assert.equal(waitForRun(v, { ...click, kind: 'ability', runTargets: ['rd'] }), false)
  assert.equal(waitForRun({ ...v, runner: { ...v.runner, clicks: 1 } }, click), false)
  const c = opening('corp').project('corp')
  assert.equal(waitForRun(c, c.actions.find(a => a.kind === 'credit')!), false)
})

test('Both seats sample only the registered copies and respect partial R&D and hand disclosures', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = opening(side), rival = side === 'corp' ? 'runner' : 'corp'
    const list = side === 'corp' ? runner.cards : corp.cards
    const view = g.project(side)
    const title = g[rival].hand[0].id
    const top = [g.corp.deck[0].id, '', g.corp.deck[2].id]
    const memory: Memory = { revealed: { side, top, size: view.corp.deck, at: view.logCount!, offset: 0,
      hand: [title], handSize: view[rival].hand.length } }
    const x = observeDecision(view, 2, memory, list)
    const draws = worlds(x, list, 5)
    assert.equal(draws.length, 5)
    const stack = { side, at: view.logCount!, offset: 0, size: view.runner.deck,
      top: g.runner.deck.slice(0, 2).map(p => p.id) }
    const reserved = worlds(x, list, 5, 0, stack)
    assert.equal(reserved.length, 5)
    for (const w of reserved) {
      assert.deepEqual(w.puzzle.runner.deck!.slice(0, 2), stack.top)
      assert.deepEqual(w.runner.cards, runner.cards)
    }
    assert.equal(worlds(x, list, 5, 0, { ...stack, side: rival }).length, 0)
    assert.deepEqual(draws.slice(2).map(w => w.puzzle), worlds(x, list, 3, 2).map(w => w.puzzle))
    for (const w of draws) {
      assert.deepEqual(w.corp.cards, corp.cards)
      assert.deepEqual(w.runner.cards, runner.cards)
      assert.deepEqual(Object.keys(w.corp.cards), Object.keys(draws[0].corp.cards))
      assert.deepEqual(Object.keys(w.runner.cards), Object.keys(draws[0].runner.cards))
      assert.ok(w.puzzle[rival].hand?.includes(title))
      assert.equal(w.puzzle.corp.deck![0], top[0])
      assert.equal(w.puzzle.corp.deck![2], top[2])
      const simulated = branch(x, w)
      assert.ok(simulated)
      assert.ok(view.actions.every(a => simulated.resolve(a)))
      assert.equal(simulated.g.corp.deck[2].id, top[2])
      assert.deepEqual(simulated.mem.revealed?.top, top)
      assert.deepEqual(simulated.g.project(rival).decklist, list)
    }
    // Preserve all disclosed positions while changing the private order.
    const tail = g.corp.deck.splice(3).reverse()
    g.corp.deck.push(...tail)
    g.runner.deck.reverse()
    g[rival].hand.reverse()
    const next = observeDecision(g.project(side), 2, structuredClone(memory), list)
    assert.deepEqual(worlds(next, list, 5).map(w => w.puzzle), draws.map(w => w.puzzle))
    memory.revealed!.top = ['sure_gamble']
    assert.deepEqual(worlds(x, list, 1), [])
  }
})

test('A disclosed ice stays in place through sampling, and incompatible action windows are rejected', () => {
  const g = opening('runner')
  const ice = g.corp.deck.find(p => p.card.type === 'ice')!
  exercise(g.install(ice, 'hq', Infinity), pass)
  ice.marks.runnerSeen = 1
  const v = g.project('runner')
  const f = v.servers[0].ice.at(-1)!
  assert.equal(f.seenId, ice.id)
  assert.ok(!f.id)
  const x = observeDecision(v, 2, {}, corp.cards)
  const deals = worlds(x, corp.cards, 6)
  assert.ok(deals.length)
  for (const w of deals) assert.equal(idOf(w.puzzle.servers![0].ice!.at(-1)!), ice.id)
  const bad = { ...x, v: { ...v, actions: [] } }
  assert.equal(branch(bad, deals[0]), undefined)
  assert.deepEqual(worlds(observeDecision(g.project('omni'), 2, {}, corp.cards), corp.cards, 1), [])
})
