import assert from 'node:assert/strict'
import test from 'node:test'
import { breakPool } from '../../ai/breakDiscounts.ts'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { remoteStopRisk } from '../../ai/runner/remoteOdds.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('A threatened score warrants installing a funded decoder before probing likely code gates', () => {
  const list = { enigma: 3, quandary: 3, ice_wall: 1, project_atlas: 2 }
  function position(ice: string) {
    const g = fixture('weyland_consortium_building_a_better_world')
    const prize = put(g, 'project_atlas', 'new')
    prize.counters.advancement = 1
    put(g, ice, prize.server!)
    g.corp.extraPoints = g.goal - 2
    g.corp.credits = 8
    g.runner.credits = 7
    g.runner.clicks = 2
    for (const id of ['gordian_blade', 'corroder', 'surfer', 'disrupter']) add(g, id)
    g.check()
    const runner = hardPilot(g, 'runner', list)
    const pick = () => {
      const options = g['clickActions']('runner')
      const v = decisionView(g, { side: 'runner', phase: 'action', options })
      const chosen = rank(context(v, 'hard', {}, list))!
      return { chosen, offer: options[v.actions.indexOf(chosen.action)] }
    }
    return { g, pick, prize, runner }
  }
  const { g, pick, prize, runner } = position('enigma')
  const first = pick()
  assert.equal(first.chosen.action.id, 'gordian_blade')
  assert.deepEqual(first.chosen, position('ice_wall').pick().chosen)
  play(first.offer.exec!(), runner)
  const second = pick()
  assert.equal(second.chosen.action.server, prize.server)
  play(second.offer.exec!(), d => {
    if (d.side === 'runner') return runner(d)
    const rez = d.options.findIndex(t => t.kind === 'rez')
    return rez >= 0 ? rez : next(d)
  })
  assert.ok(g.runner.scored.includes(prize))
})

test('One cheap barrier can guard either slot but only spare clicks buy its directive break', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const root = put(g, 'project_atlas', 'new')
  put(g, 'ice_wall', root.server!)
  put(g, 'tollbooth', root.server!)
  put(g, 'always_be_running')
  g.corp.credits = 5
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { ice_wall: 1, tollbooth: 3, project_atlas: 3 })
  const site = x.server(root.server)!, pool = breakPool(x)
  const risk = (clicks: number) => remoteStopRisk(x, site, site.ice, '', 0, clicks, pool, 0)
  assert.equal(risk(1), 0.5)
  assert.equal(risk(2), 0)
  assert.equal(pool.usedCrew, undefined)
})
