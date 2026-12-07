import assert from 'node:assert/strict'
import test from 'node:test'
import { observeDecision } from '../../ai/memory.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

test('Complete either half of a remote before cashing out, reserving the last click for the operation', () => {
  for (const needIce of [true, false]) {
    const g = fixture()
    g.active = 'corp'
    g.corp.credits = 1
    const full = put(g, 'regolith_mining_license', 'new').server!
    put(g, 'palisade', full)
    const site = put(g, needIce ? 'tiered_subscription' : 'palisade', 'new').server!
    const install = add(g, needIce ? 'drafter' : 'tiered_subscription')
    const income = add(g, 'fully_operational')
    function next(clicks: number) {
      g.corp.clicks = clicks
      g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
      const v = g.project('corp')
      v.decklist = {
        fully_operational: 2, regolith_mining_license: 1, tiered_subscription: 1,
        palisade: needIce ? 1 : 2, drafter: Number(needIce),
      }
      return rank(observeDecision(v, 'hard', {}, { red_team: 3 }))!.action
    }
    const first = next(2)
    assert.equal(first.card, install.uid)
    assert.equal(first.server, site)
    assert.equal(next(1).card, income.uid)
  }
})

test('A funded remote network switches from growth to income until an advancement payoff returns', () => {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 2
  g.corp.credits = 1
  const mines = Array.from({ length: 3 }, () => put(g, 'regolith_mining_license', 'new'))
  for (const mine of mines) put(g, 'palisade', mine.server!)
  const lane = put(g, 'drafter', 'new').server!
  const asset = add(g, 'tiered_subscription')
  const income = add(g, 'fully_operational')
  const flood = add(g, 'flood_the_market', 'discard')
  const memory = {}
  function choose() {
    g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
    const v = g.project('corp')
    v.decklist = {
      fully_operational: 2, flood_the_market: 1, regolith_mining_license: 3,
      tiered_subscription: 1, palisade: 3, drafter: 1,
    }
    return rank(observeDecision(v, 'hard', memory, { red_team: 3 }))!.action
  }
  assert.equal(choose().card, income.uid)
  g.move(flood, 'hand')
  const next = choose()
  assert.equal(next.card, asset.uid)
  assert.equal(next.server, lane)
  g.move(flood, 'discard')
  assert.equal(choose().card, income.uid)
  g.move(mines[0], 'discard')
  assert.equal(choose().card, asset.uid)
})
