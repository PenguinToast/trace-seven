import test from 'node:test'
import assert from 'node:assert/strict'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { drainPayoff } from '../../ai/runner/historical.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('The last click switches from a central to a possible game-ending remote score when the Corp can pay', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const root = put(g, 'project_vitruvius', 'new')
  add(g, 'hedge_fund')
  put(g, 'r_d_interface')
  for (let i = 0; i < 4; i++) add(g, 'surfer')
  g.corp.extraPoints = g.goal - 2
  g.runner.clicks = 1
  g.runner.credits = 9
  g.check()
  const choose = (bank: number) => {
    g.corp.credits = bank
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [...g['basics']('runner')] })
    const x = context(v, 'hard', {}, { project_vitruvius: 3, pad_campaign: 3, hedge_fund: 2 })
    return rank(x)!
  }
  assert.equal(choose(2).action.server, 'rd')
  const urgent = choose(3)
  assert.equal(urgent.action.server, root.server)
  assert.ok(urgent.window!.wins > 0)
  assert.equal(urgent.prize, undefined)
})

test('A transfer buys a turn only at the scoring threshold. It cannot buy the same time against a campaign payout', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const root = put(g, 'project_vitruvius', 'new')
  const offer = (bank: number) => {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
    return drainPayoff(context(v, 'hard', {}, { project_vitruvius: 3, adonis_campaign: 1 }),
      'diversion_of_funds', bank, 4, 1, 2)
  }
  assert.equal(offer(5).window, undefined)
  assert.equal(offer(4).window?.server, root.server)
  assert.ok(offer(4).score > offer(5).score)
  rez(g, 'adonis_campaign', 'new')
  assert.equal(offer(4).window, undefined)
})

test('Digging can be a way to contest this turn, but needs enough time for both an install and a run', () => {
  const g = fixture('haas_bioroid_engineering_the_future')
  const root = put(g, 'project_vitruvius', 'new')
  rez(g, 'enigma', root.server!)
  g.corp.extraPoints = g.goal - 2
  g.corp.credits = 3
  g.runner.credits = 8
  g.runner.deck.length = 0
  for (const id of ['corroder', 'gordian_blade', 'gordian_blade']) add(g, id, 'deck')
  for (let i = 0; i < 5; i++) add(g, 'surfer')
  g.check()
  function choose(clicks: number) {
    g.runner.clicks = clicks
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    v.decklist = { surfer: 5, gordian_blade: 2, corroder: 1 }
    return rank(context(v, 'hard', {}, { project_vitruvius: 3, enigma: 2, pad_campaign: 1 }))!
  }
  const now = choose(3)
  assert.deepEqual(now.dig?.outs, ['gordian_blade'])
  assert.ok(Math.abs(now.dig!.probability - 2 / 3) < 1e-9)
  assert.equal(now.sequence?.at(-1), root.server)
  g.runner.deck.reverse()
  assert.deepEqual(choose(3), now)
  assert.equal(choose(2).dig, undefined)
})
