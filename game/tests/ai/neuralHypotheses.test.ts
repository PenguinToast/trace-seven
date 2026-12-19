import assert from 'node:assert/strict'
import test from 'node:test'
import { eventCursor } from '../../engine/eventWindow.ts'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { describe, hypothesis, truth, updateAges } from '../../bench/neural/hypotheses.ts'
import { observeStack } from '../../bench/neural/stackMemory.ts'
import { worlds } from '../../bench/neural/worlds.ts'
import { cards, decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { idOf } from '../../puzzles/types.ts'
import type { Side } from '../../types.ts'
import { exercise, pass } from '../rulings/corpRulingsHelpers.ts'

const corp = decks['starter-corp'], runner = decks['starter-runner']
const ids = Object.keys(cards).sort()
const index = (id: string) => ids.indexOf(id) + 1

function opening(side: Side) {
  const g = new Match('joint-belief', corp, runner)
  const m = { corp: {}, runner: {} }
  for (let i = 0; i < 50; i++) {
    const actor = g.actingSeat, v = g.project(actor)
    if (actor === side && v.phase === 'action') return g
    g.apply(actor, choose(v, 2, m[actor]))
  }
  throw Error('Expected an opening action')
}

test('Both seats condition on registrations and exclude known hand and deck copies from joint targets', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = opening(side), other = side === 'corp' ? 'runner' : 'corp'
    const list = side === 'corp' ? runner.cards : corp.cards
    const v = g.project(side)
    const known = g[other].hand[0].id
    const m: Memory = { revealed: { side, top: [g.corp.deck[0].id], size: v.corp.deck,
      hand: [known], handSize: v[other].hand.length, cursor: eventCursor(v) } }
    const x = observeDecision(v, 2, m, list), ages = new Map<string, number>()
    const stack = { ...observeStack(v), top: [g.runner.deck[0].id] }
    const d = describe(x, list, ages, stack)
    assert.equal(d.state[0], +(side === 'runner'))
    assert.ok(d.board.every(row => row.length === 32))
    assert.ok(d.board.some(row => row[1] === 28 && row[0] === index(stack.top[0])))
    assert.ok(d.slots.every(row => row.length === 16 && row[0] < 4))
    for (const [deck, zone] of [[corp, 1], [runner, 2]] as const) {
      const counts = Object.fromEntries(d.board.filter(b => b[1] === zone).map(b => [ids[b[0]-1], b[4]]))
      assert.deepEqual(counts, deck.cards)
    }
    const hand = d.slots.filter(s => s[0] === 3)
    assert.equal(hand.length, g[other].hand.length - 1)
    for (const slot of hand) assert.deepEqual(slot, hand[0])
    const y = truth(x, g, d)!
    const slice = (a: number[]) => a.filter((_, i) => d.slots[i][0] === 3)
    assert.deepEqual(slice(y), g[other].hand.slice(1).map(p => index(p.id)).sort((a, b) => a - b))
    const samples = worlds(x, list, 4, 0, stack)
    assert.ok(samples.length)
    for (const w of samples) {
      const held = w.puzzle[other].hand!.map(index)
      held.splice(held.indexOf(index(known)), 1)
      assert.deepEqual(slice(hypothesis(x, w, d)), held.sort((a, b) => a - b))
    }
    g[other].hand.reverse()
    assert.deepEqual(truth(x, g, d), y)
    // A visible copy already accounts for the remembered title.
    v[other].hand[0].id = known
    assert.deepEqual(truth(x, g, describe(x, list, ages, stack)), y)
    const different = g.corp.deck.findIndex(p => p.id !== g.corp.deck[0].id)
    g.corp.deck.unshift(...g.corp.deck.splice(different, 1))
    assert.equal(truth(x, g, d), undefined)
  }
})

test('Unknown installations and tops share the same addresses across real and sampled assignments', () => {
  const g = opening('runner'), ages = new Map<string, number>()
  const agenda = g.corp.deck.find(p => p.card.type === 'agenda')!
  const ice = g.corp.deck.find(p => p.card.type === 'ice')!
  exercise(g.install(agenda, 'new', Infinity), pass)
  exercise(g.install(ice, agenda.server!, Infinity), pass)
  const v = g.project('runner'), x = observeDecision(v, 2, {}, corp.cards)
  const stack = observeStack(v)
  const d = describe(x, corp.cards, ages, stack)
  const site = v.servers.findIndex(s => s.id === agenda.server) + 1
  const rootSlot = d.slots.findIndex(s => s[0] === 2 && s[3] === site)
  const iceSlot = d.slots.findIndex(s => s[0] === 1 && s[3] === site)
  for (const i of [iceSlot, rootSlot]) {
    const [, piece, server] = d.slots[i]
    assert.equal(d.board[piece-1][0], 0)
    assert.equal(d.board[server-1][1], 14)
    assert.equal(d.slots[i][8], 1)
  }
  assert.ok(d.board.some(b => b[1] === 29 && b[4] === 2 && !b[0]))
  const real = truth(x, g, d)!
  assert.equal(real[iceSlot], index(ice.id))
  assert.equal(real[rootSlot], index(agenda.id))
  assert.deepEqual(real.slice(-2), [index(g.corp.deck[0].id), index(g.runner.deck[0].id)])
  const draws = worlds(x, corp.cards, 4, 0, stack)
  assert.ok(draws.length)
  for (const w of draws) {
    const sampled = hypothesis(x, w, d), s = w.puzzle.servers![site-1]
    assert.equal(sampled[iceSlot], index(idOf(s.ice![0])))
    assert.equal(sampled[rootSlot], index(idOf(s.root![0])))
    assert.deepEqual(sampled.slice(-2), [index(w.puzzle.corp.deck![0]), index(w.puzzle.runner.deck![0])])
  }
  // Vary the hidden deal while preserving all observable facts.
  g.corp.deck.reverse()
  g.runner.deck.reverse()
  g.corp.hand.reverse()
  const changed = observeDecision(g.project('runner'), 2, {}, corp.cards)
  assert.deepEqual(describe(changed, corp.cards, ages, stack), d)
  assert.deepEqual(worlds(changed, corp.cards, 4, 0, stack).map(w => hypothesis(changed, w, d)),
    draws.map(w => hypothesis(x, w, d)))
  assert.notDeepEqual(truth(changed, g, d), real)

  ice.marks.runnerSeen = 1
  const disclosed = observeDecision(g.project('runner'), 2, { knownRoots: { [agenda.uid]: agenda.id } }, corp.cards)
  assert.equal(describe(disclosed, corp.cards, ages).slots.some(s => s[3] === site), false)
})

test('Observed age survives repeat decisions but resets when a card moves or disappears', () => {
  const g = opening('runner'), ages = new Map<string, number>()
  const guard = g.corp.deck.find(p => p.card.type === 'ice')!
  exercise(g.install(guard, 'hq', Infinity), pass)
  const v = g.project('runner'), x = observeDecision(v, 2, {}, corp.cards)
  const age = (site: number) => describe(x, corp.cards, ages).slots.find(s => s[0] === 1 && s[3] === site && s[4] === 1)![5]
  const original = v.servers[0].ice
  const i = original.findIndex(f => f.uid === guard.uid)
  original.unshift(...original.splice(i, 1))
  updateAges(x, ages)
  v.turn += 2
  assert.equal(age(1), 2)
  assert.equal(age(1), 2)
  const piece = original.shift()!
  v.servers[1].ice.unshift(piece)
  assert.equal(age(2), 0)
  v.servers[1].ice.shift()
  updateAges(x, ages)
  v.turn++
  v.servers[1].ice.unshift(piece)
  assert.equal(age(2), 0)
})
