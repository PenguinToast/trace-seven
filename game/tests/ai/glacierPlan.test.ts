import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function board() {
  const g = fixture('jinteki_replicating_perfection')
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 14
  g.runner.credits = 8
  rez(g, 'maskirovka', 'rd')
  rez(g, 'lotus_field', 'hq')
  add(g, 'nisei_mk_ii')
  function action() {
    const v = decisionView(g, { phase: 'action', side: 'corp', options: [...g['basics']('corp')] })
    return rank(context(v, 'hard', {}, { sure_gamble: 8 }))!.action
  }
  return { g, action }
}

test('Open the protected remote for Nisei, then take the larger score when it wins', () => {
  const { g, action } = board()
  const site = rez(g, 'lotus_field', 'new').server!
  rez(g, 'sundew', site)
  add(g, 'the_future_perfect')
  assert.equal(action().server, site)
  assert.equal(action().id, 'nisei_mk_ii')
  g.corp.extraPoints = g.goal - 3
  g.check()
  assert.equal(action().id, 'the_future_perfect')
})

test('Reserve enough clicks and credits to expose the agenda for just one turn', () => {
  const { g, action } = board()
  const site = rez(g, 'lotus_field', 'new').server!
  add(g, 'hedge_fund')
  g.corp.clicks = 1
  assert.notEqual(action().id, 'nisei_mk_ii')
  g.corp.clicks = 3
  g.corp.credits = 5
  assert.equal(action().id, 'hedge_fund')
  g.corp.clicks = 2
  g.corp.credits = 9
  assert.equal(action().server, site)
})

test('A funded Caprice protects the Eli route that the Runner can click through only once', () => {
  const { g, action } = board()
  const site = rez(g, 'eli_1_0', 'new').server!
  add(g, 'caprice_nisei')
  assert.equal(action().id, 'caprice_nisei')
  put(g, 'caprice_nisei', site)
  g.corp.clicks = 2
  assert.equal(action().id, 'nisei_mk_ii')
})

test('Ash needs enough money after advancing to beat the Runner’s link and bank', () => {
  const { g, action } = board()
  const site = rez(g, 'eli_1_0', 'new').server!
  put(g, 'ash_2x3zb9cy', site)
  g.runner.credits = 20
  assert.notEqual(action().id, 'nisei_mk_ii')
  g.runner.credits = 4
  assert.equal(action().id, 'nisei_mk_ii')
})

test('A Nisei counter forces another trip through Eli after the mandatory central run', () => {
  const { g, action } = board()
  const site = rez(g, 'eli_1_0', 'new').server!
  const scored = add(g, 'nisei_mk_ii')
  g.addToScore(scored, 'corp')
  scored.counters.agenda = 1
  assert.equal(action().server, site)
  scored.counters.agenda = 0
  assert.notEqual(action().id, 'nisei_mk_ii')
})
