import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { installOptions, projectInstall } from '../../ai/runner/installEffects.ts'
import { routeOdds } from '../../ai/runner/runs.ts'
import { fixture, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('A virus can break two stops next turn on an unknown host unless its text is blanked', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const site = put(g, 'hadrians_wall', 'new').server!
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  const x = context(v, 'hard', {}, { hadrians_wall: 1, magnet: 1, project_atlas: 1 })
  const f = { id: 'botulus', uid: 'candidate' }
  assert.deepEqual(installOptions(x, { ...f, id: 'parasite' }), [])
  const [choice] = installOptions(x, f)
  assert.equal(choice?.card, x.server(site)!.ice[0].uid)
  function reach(turns: number) {
    const y = projectInstall(x, f, choice, turns)
    return routeOdds(y, y.server(site)!)!.steal
  }
  assert.equal(reach(0), 0)
  assert.equal(reach(1), 0.5)
  assert.equal(x.server(site)!.ice[0].id, undefined)
})

test('An install counter can trash its host and return memory, but respects protected ice', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  put(g, 'grimoire')
  const wall = rez(g, 'ice_wall', 'new')
  const site = wall.server!
  const protectedIce = rez(g, 'architect', site)
  const v = decisionView(g, { side: 'runner', phase: 'action', options: [] })
  v.runner.memory = 1
  const x = context(v, 'hard', {})
  const f = { id: 'parasite', uid: 'candidate' }
  const removed = projectInstall(x, f, { card: wall.uid })
  assert.equal(removed.server(site)!.ice.length, 1)
  assert.equal(removed.v.runner.memory, 0)
  const kept = projectInstall(x, f, { card: protectedIce.uid }, 4)
  assert.equal(kept.server(site)!.ice.length, 2)
  assert.equal(kept.v.runner.memory, 1)
  assert.ok(kept.face(protectedIce.uid)!.strength! <= 0)
})

test('An install alone cannot pay the click to move a breaker onto its host', () => {
  const g = fixture()
  rez(g, 'ice_wall', 'hq')
  rez(g, 'ice_wall', 'hq')
  g.runner.clicks = 1
  const x = context(g.project('runner'), 'hard', {}, { ice_wall: 2, project_atlas: 1 })
  const y = projectInstall(x, { id: 'knight', uid: 'candidate' })
  assert.equal(routeOdds(y, y.server('hq')!)!.breach, 0)
})

test('A server-bound breaker covers its host and that server’s other layers only', () => {
  const g = fixture()
  const host = rez(g, 'guard', 'rd')
  rez(g, 'guard', 'rd')
  rez(g, 'guard', 'hq')
  const x = context(g.project('runner'), 'hard', {}, { guard: 3, project_atlas: 1 })
  const f = { id: 'living_mural', uid: 'candidate' }
  const choice = installOptions(x, f).find(t => t?.card === host.uid)
  assert.ok(choice)
  const y = projectInstall(x, f, choice)
  assert.equal(routeOdds(y, y.server('rd')!)!.breach, 1)
  assert.equal(routeOdds(y, y.server('hq')!)!.breach, 0)
})
