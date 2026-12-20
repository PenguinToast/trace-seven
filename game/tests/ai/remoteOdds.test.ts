import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { routeOdds, run } from '../../ai/runner/runs.ts'
import { scoreWindow } from '../../ai/runner/scoreWindow.ts'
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

test('Grip lost at run start cannot also pay for passage', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const site = put(g, 'nisei_mk_ii', 'new').server!
  for (const id of ['reboot_phlegethon', 'reboot_thicket']) rez(g, id, site)
  put(g, 'corroder')
  for (const id of ['sure_gamble', 'mimic', 'faerie']) add(g, id)
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const breach = (credits: number) => {
    const x = context({ ...v, runner: { ...v.runner, credits } }, 'hard', {}, { nisei_mk_ii: 1 })
    return routeOdds(x, x.server(site)!)!.breach
  }
  // Two net damage leaves one card for a free break. Pump from
  // strength two to five and pay for the remaining subroutine.
  assert.equal(breach(4), 1)
  assert.equal(breach(3), 0)
  g.runner.credits = 4
  play(g.makeRun(site), hardPilot(g, 'runner', { nisei_mk_ii: 1 }))
  assert(g.runner.scored.some(t => t.id === 'nisei_mk_ii'))
  assert.equal(g.runner.credits, 0)
})

test('A breach only denies the winning score in worlds where we can take that particular agenda', () => {
  const g = fixture('jinteki_personal_evolution')
  const root = put(g, 'nisei_mk_ii', 'new')
  root.counters.advancement = 2
  put(g, 'ice_wall', root.server!)
  put(g, 'corroder')
  for (const id of ['faerie', 'mimic', 'yog_0', 'sure_gamble']) add(g, id)
  g.corp.credits = 9
  g.corp.extraPoints = g.goal - 2
  g.check()
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  function forecast(credits: number, hand = v.runner.hand) {
    const list = { ice_wall: 1, enigma: 1, nisei_mk_ii: 1, napd_contract: 1, fetal_ai: 1 }
    const x = context({ ...v, runner: { ...v.runner, credits, hand } }, 'hard', {}, list)
    const site = x.server(root.server)!
    const odds = routeOdds(x, site, '', 8, { byAgenda: true })!
    assert.equal(odds.breach, 0.5)
    const reach = (id: string) => odds.agendaReach!.get(id) ?? 0
    if (hand.length >= 4) {
      const denied = scoreWindow(x, site).candidates.reduce((p, t) => p + t.ready * reach(t.id), 0)
      assert(denied > 0)
      assert.equal(run(x, site).window!.wins, denied)
    }
    return Object.keys(list).slice(2).map(reach)
  }
  // Half the defenses stop us. The others cost a credit to pass.
  assert.deepEqual(forecast(4), [0.5, 0, 0.5])
  assert.deepEqual(forecast(5), [0.5, 0.5, 0.5])
  assert.deepEqual(forecast(9, v.runner.hand.slice(0, 1)), [0.5, 0.5, 0])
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

test('A run-start strength choice applies to one breaker across all layers, including the live prompt', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const prize = put(g, 'project_atlas', 'new')
  const site = prize.server!
  for (const id of ['lotus_field', 'lotus_field', 'wall_of_static']) rez(g, id, site)
  for (const id of ['sure_gamble', 'mimic']) add(g, id)
  for (const id of ['corroder', 'yog_0', 'net_ready_eyes']) put(g, id)
  g.runner.credits = 2
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const list = { project_atlas: 1 }
  const odds = (credits: number) => {
    const x = context({ ...v, runner: { ...v.runner, credits } }, 'hard', {}, list)
    return routeOdds(x, x.server(site)!)!.steal
  }
  // Both tools could use the boost. Yog must have it to pass the gates,
  // leaving two credits to pump Corroder and break the outer barrier.
  assert.equal(odds(1), 0)
  assert.equal(odds(2), 1)
  play(g.makeRun(site), hardPilot(g, 'runner', list))
  assert.ok(g.runner.scored.includes(prize))
})

test('The run-start choice cannot depend on which hidden ice the Corp will rez', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const site = put(g, 'project_atlas', 'new').server!
  put(g, 'lotus_field', site)
  for (const id of ['sure_gamble', 'mimic']) add(g, id)
  for (const id of ['corroder', 'yog_0', 'net_ready_eyes']) put(g, id)
  g.runner.credits = 1
  g.corp.credits = 10
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { lotus_field: 1, wall_of_static: 1, project_atlas: 1 })
  // One credit suffices for either ice only with the matching bonus.
  assert.equal(routeOdds(x, x.server(site)!)!.breach, 0.5)
  // Without a registered list, neither hidden print is available to price.
  const blind = context(v, 'medium', {})
  assert.equal(routeOdds(blind, blind.server(site)!), undefined)
})

test('Partial counter breaks leave enough clicks for a second bioroid', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const prize = put(g, 'project_atlas', 'new')
  const site = prize.server!
  for (const id of ['eli_1_0', 'eli_1_0', 'reboot_hudson_1_0']) rez(g, id, site)
  put(g, 'corroder')
  const tool = put(g, 'reboot_d4v1d')
  const list = { project_atlas: 1 }
  g.runner.credits = 5
  g.runner.clicks = 4
  const chance = (counters: number) => {
    tool.counters.power = counters
    const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
    const x = context(v, 'hard', {}, list)
    return routeOdds(x, x.server(site)!)!.steal
  }
  assert.equal(chance(0), 0)
  assert.equal(chance(1), 1)
  g.runner.clicks-- // Pay for the basic run.
  play(g.makeRun(site), hardPilot(g, 'runner', list))
  assert.ok(g.runner.scored.includes(prize))
})

test('The same power counter cannot supplement clicks on two bioroids', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const site = put(g, 'project_atlas', 'new').server!
  rez(g, 'reboot_hudson_1_0', site)
  rez(g, 'reboot_hudson_1_0', site)
  put(g, 'reboot_d4v1d').counters.power = 1
  g.runner.clicks = 3
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { project_atlas: 1 })
  // Two spare clicks and one counter only answer three of four stops.
  assert.equal(routeOdds(x, x.server(site)!)!.steal, 0)
})
