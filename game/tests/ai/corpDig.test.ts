import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, next, play } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function winTurn(g: ReturnType<typeof fixture>, list: Record<string, number>) {
  const memory: Memory = {}
  assert.throws(() => play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const visible = decisionView(g, d)
    visible.decklist = list
    return visible.actions.indexOf(decide(visible, 'hard', memory, {}).action)
  }), () => g.winner === 'corp')
}

test('Count distinct lethal draws without replacement and honor a known R&D prefix', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.runner.tags = 2
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  g.corp.deck.splice(3)
  for (const id of ['anonymous_tip', 'ice_wall', 'scorched_earth']) add(g, id)
  for (const id of ['scorched_earth', 'high_profile_target']) add(g, id, 'deck')
  const list = { anonymous_tip: 1, ice_wall: 1, scorched_earth: 2, high_profile_target: 1, hedge_fund: 3 }
  const v = decisionView(g, { side: 'corp', phase: 'action', options: g['clickActions']('corp') })
  v.decklist = list
  const x = context(v, 'hard', {}, {})
  const first = rank(x)!
  assert.equal(first.action.id, 'anonymous_tip')
  // Of ten possible three-card hands only the three Hedge Funds miss.
  assert.deepEqual(first.dig, { probability: 0.9, draws: 3, outs: ['high_profile_target', 'scorched_earth'] })
  assert.equal(rank({ ...x, rd: ['hedge_fund', 'hedge_fund', 'hedge_fund'] })!.dig, undefined)
  assert.equal(rank({ ...x, rd: ['hedge_fund', 'high_profile_target'] })!.dig?.probability, 1)
  winTurn(g, list)
})

function tip(deck: string[]) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.deck.length = 0
  const list: Record<string, number> = { anonymous_tip: 1, ice_wall: 3 }
  for (const id of ['anonymous_tip', 'ice_wall', 'ice_wall', 'ice_wall']) add(g, id)
  for (const id of deck) {
    add(g, id, 'deck')
    list[id] = (list[id] ?? 0) + 1
  }
  function pick(rd?: string[]) {
    const v = decisionView(g, { side: 'corp', phase: 'action', options: g['clickActions']('corp') })
    v.decklist = list
    const x = context(v, 'hard', {}, {})
    return rank(rd ? { ...x, rd } : x)!
  }
  return { g, pick, win: () => winTurn(g, list) }
}

test('Count overlapping lethal pairs once, including two copies of the same operation', () => {
  const { g, pick, win } = tip(['hedge_fund', 'hedge_fund', 'scorched_earth', 'scorched_earth', 'high_profile_target'])
  g.runner.tags = 2
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  g.corp.credits = 6
  const first = pick()
  assert.equal(first.action.id, 'anonymous_tip')
  assert.deepEqual(first.dig?.outs, [])
  assert.deepEqual(first.dig?.sets?.map(pair => [...pair].sort()).sort(), [
    ['high_profile_target', 'scorched_earth'], ['scorched_earth', 'scorched_earth'],
  ])
  // Six hands hit exactly twice. One hits three times and counts only once.
  assert.ok(Math.abs(first.dig!.probability - 7 / 10) < 1e-10)
  g.corp.deck.reverse()
  const reversed = pick()
  assert.equal(reversed.action.id, first.action.id)
  assert.deepEqual(reversed.dig, first.dig)
  g.corp.deck.reverse()
  assert.ok(Math.abs(pick(['scorched_earth', 'hedge_fund']).dig!.probability - 2 / 3) < 1e-10)
  assert.equal(pick(['hedge_fund', 'hedge_fund']).dig, undefined)
  // With four tags, the six hands containing High-Profile Target win.
  // Two of the other four contain both copies of Scorched Earth.
  g.runner.tags = 4
  const mixed = pick().dig!
  assert.deepEqual(mixed.outs, ['high_profile_target'])
  assert.ok(Math.abs(mixed.probability - 8 / 10) < 1e-10)
  g.runner.tags = 2
  g.corp.credits = 5
  // Only the cheaper mixed pair remains affordable.
  assert.equal(pick().dig?.probability, 0.5)
  win()
})

test('Drawing two hits on the penultimate click also requires a funded click source', () => {
  const { g, pick, win } = tip(['hedge_fund', 'biotic_labor', 'scorched_earth', 'scorched_earth'])
  g.runner.tags = 1
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  g.corp.clicks = 2
  g.corp.credits = 9
  assert.equal(pick().dig, undefined)
  g.corp.credits++
  g.corp.clicks = 1
  assert.equal(pick().dig, undefined)
  g.corp.clicks = 2
  const first = pick()
  assert.equal(first.action.id, 'anonymous_tip')
  assert.equal(first.dig?.probability, 1 / 4)
  assert.deepEqual(first.dig?.sets?.map(set => [...set].sort()), [['biotic_labor', 'scorched_earth', 'scorched_earth']])
  win()
})

test('Find a winning agenda and its extra click even when neither is in HQ', () => {
  const { g, pick, win } = tip(['hedge_fund', 'hedge_fund', 'clone_retirement', 'biotic_labor'])
  g.corp.extraPoints = g.goal - 1
  g.check()
  g.corp.credits = 6
  const first = pick()
  assert.equal(first.action.id, 'anonymous_tip')
  assert.deepEqual(first.dig?.outs, [])
  assert.equal(first.dig?.probability, 0.5)
  assert.deepEqual(first.dig?.sets?.map(set => [...set].sort()), [['biotic_labor', 'clone_retirement']])
  win()
  assert.equal(g.corp.scored[0]?.id, 'clone_retirement')
})
