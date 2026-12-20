import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { routeOdds } from '../../ai/runner/runs.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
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
  const site = x.server(root.server)!
  const risk = (clicks: number) => 1 - routeOdds({ ...x, v: { ...v, runner: { ...v.runner, clicks: clicks + 1 } } }, site)!.breach
  assert.equal(risk(1), 0.5)
  assert.equal(risk(2), 0)
  assert.equal(risk(1), 0.5)
})

test('Hidden layers compete for rez money and share the bank needed for a taxed steal', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const root = put(g, 'project_atlas', 'new')
  for (let i = 0; i < 3; i++) put(g, 'wall_of_static', root.server!)
  put(g, 'corroder')
  const aid = put(g, 'reboot_epiph4ny')
  aid.counters.credit = 1
  play(g.play(add(g, 'reboot_predictive_algorithm')))
  const price = (corp: number, runner: number) => {
    g.corp.credits = corp
    g.runner.credits = runner
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
    const x = context(v, 'hard', {}, { wall_of_static: 3, project_atlas: 3 })
    return routeOdds(x, x.server(root.server!)!)!
  }
  // Each rez costs three. Each encounter costs two. The one
  // restricted credit cannot also pay part of the three-credit steal.
  assert.deepEqual(price(5, 4).costs, [{ cash: 4, clicks: 1, weight: 1 }])
  const both = price(6, 4)
  assert.equal(both.breach, 1)
  assert.equal(both.steal, 0)
  assert.deepEqual(price(6, 6).costs, [{ cash: 6, clicks: 1, weight: 1 }])
  assert.equal(price(9, 4).breach, 0)
})

test('The Corp can decline an outer rez to preserve a hard stop deeper in the server', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const root = put(g, 'project_atlas', 'new')
  put(g, 'guard', root.server!)
  put(g, 'bastion', root.server!).marks.runnerSeen = 1
  put(g, 'corroder')
  g.corp.credits = 4
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { bastion: 1, guard: 1, project_atlas: 3 })
  assert.equal(routeOdds(x, x.server(root.server!)!)!.breach, 0)
})

test('Adam cannot spend his directive twice when an exposed and a hidden layer each require a break', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const root = put(g, 'project_atlas', 'new')
  rez(g, 'ice_wall', root.server!)
  put(g, 'ice_wall', root.server!)
  put(g, 'always_be_running')
  g.runner.clicks = 5
  g.corp.credits = 1
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { ice_wall: 2, project_atlas: 3 })
  assert.equal(routeOdds(x, x.server(root.server!)!)!.breach, 0)
})

test('A projected subtype choice is fixed before any hidden ice is revealed', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const root = put(g, 'project_atlas', 'new')
  put(g, 'quandary', root.server!)
  g.corp.credits = g.runner.credits = 10
  const odds = () => {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
    v.rig.push({ id: 'chameleon', uid: 'next-install' })
    const x = context(v, 'hard', {}, { ice_wall: 1, quandary: 1, project_atlas: 2 })
    return routeOdds(x, x.server(root.server!)!)!.breach
  }
  assert.equal(odds(), 0.5)
  put(g, 'ice_wall', root.server!)
  assert.equal(odds(), 0)
  put(g, 'corroder')
  assert.equal(odds(), 1)
})
