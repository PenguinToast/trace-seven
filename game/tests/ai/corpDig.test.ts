import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, next, play } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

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
  const memory: Memory = {}
  assert.throws(() => play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const visible = decisionView(g, d)
    visible.decklist = list
    return visible.actions.indexOf(decide(visible, 'hard', memory, {}).action)
  }), () => g.winner === 'corp')
})
