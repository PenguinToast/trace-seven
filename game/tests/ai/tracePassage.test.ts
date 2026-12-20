import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { routeOdds } from '../../ai/runner/runs.ts'
import { fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('A trace route reserves the preceding Corp income and the steal cost', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const ag = put(g, 'napd_contract', 'new')
  rez(g, 'caduceus', ag.server!)
  g.corp.credits = 1
  const list = { napd_contract: 1, caduceus: 1, hedge_fund: 8 }
  function check(cr: number) {
    g.runner.credits = cr
    const options = g['clickActions']('runner')
    const x = context(decisionView(g, { side: 'runner', phase: 'action', options }), 'hard', {}, list)
    return routeOdds(x, x.server(ag.server!)!)!
  }
  assert.equal(check(5).breach, 0)
  assert.equal(check(6).breach, 1)
  assert.equal(check(9).steal, 0)
  assert.equal(check(10).steal, 1)
  rez(g, 'rutherford_grid', ag.server!)
  assert.equal(check(10).steal, 0)
})

test('A Runner without a decoder can still pay through Doublespeak for a visible agenda', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const ag = put(g, 'oaktown_renovation', 'new')
  rez(g, 'reboot_doublespeak', ag.server!)
  g.corp.credits = 1
  g.runner.credits = 6
  const list = { oaktown_renovation: 1, reboot_doublespeak: 1, hedge_fund: 8 }
  const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
  const x = context(v, 'hard', {}, list)
  assert.equal(routeOdds(x, x.server(ag.server!)!)?.steal, 1)
  play(g.makeRun(ag.server!), hardPilot(g, 'runner', list))
  assert.ok(g.runner.scored.includes(ag))
})

test('Two stop traces share the Corp bank but require separate Runner payments', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const ag = put(g, 'oaktown_renovation', 'new')
  rez(g, 'reboot_draco', ag.server!)
  rez(g, 'reboot_draco', ag.server!)
  g.corp.credits = 2
  g.runner.clicks = 1
  g.runner.extraPoints = g.goal - 2
  const list = { oaktown_renovation: 1, reboot_draco: 2, hedge_fund: 8 }
  function pick(cr: number) {
    g.runner.credits = cr
    g.check()
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    return decide(v, 'hard', {}, list).action.server
  }
  // Two base-three traces plus up to two credits of boosts in total.
  assert.notEqual(pick(7), ag.server)
  assert.equal(pick(8), ag.server)
})
