import assert from 'node:assert/strict'
import test from 'node:test'
import { breakPool, spend } from '../../ai/breakDiscounts.ts'
import { bioroidClicks, serverDefense } from '../../ai/corp/defense.ts'
import { context } from '../../ai/context.ts'
import { openIce, planBreak } from '../../ai/encounters.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Apex offers a spare install and keeps the only Apocalypse and breaker', () => {
  const g = fixture(undefined, 'apex_invasive_predator')
  add(g, 'apocalypse')
  add(g, 'endless_hunger')
  const spare = add(g, 'reboot')
  play(g.emit('turnStart'), hardPilot(g, 'runner'))
  assert.equal(spare.zone, 'installed')
  play(g.emit('turnStart'), hardPilot(g, 'runner'))
  assert.equal(g.runner.hand.length, 2)
})

test('Endless Hunger budgets facedown cards without activating them or revealing their faces', () => {
  const g = fixture(undefined, 'apex_invasive_predator', true)
  const hunger = put(g, 'endless_hunger')
  const fodder = add(g, 'faust')
  play(g.installFacedown([fodder], g.runner.identity))
  rez(g, 'ice_wall')
  const wall = rez(g, 'ice_wall')
  const v = g.project('runner'), x = context(v, 'hard', {})
  assert.equal(v.rig.find(t => t.id === 'faust')!.facedown, true)
  for (const side of ['corp', 'spectator'] as const)
    assert.equal(g.project(side).rig.some(t => t.id === 'faust'), false)
  assert.deepEqual(x.breakers.map(t => t.id), ['endless_hunger'])
  const hq = x.server('hq')!, pool = breakPool(x)
  const first = planBreak(x, hq.ice[1], hq, '', pool)
  assert.equal(first.cost, 0)
  spend(pool, first.used)
  assert.equal(planBreak(x, hq.ice[0], hq, '', pool).cost, Infinity)
  const r = run(g, wall)
  r.phase = 'encounter-ice'
  use(g, hunger, 'encounter-ice', hardPilot(g, 'runner'))
  assert.equal(fodder.zone, 'discard')
  assert.equal(hunger.zone, 'installed')
  assert.equal(r.subs[0].broken, true)
})

test('Apex finishes the sweep in empty Archives when a worthwhile Apocalypse is funded', () => {
  const g = fixture(undefined, 'apex_invasive_predator')
  put(g, 'pad_campaign', 'new')
  rez(g, 'ice_wall', 'hq')
  rez(g, 'ice_wall', 'rd')
  add(g, 'apocalypse')
  add(g, 'harbinger')
  g.flags['success:hq'] = g.flags['success:rd'] = 1
  g.runner.clicks = 2
  g.runner.credits = 3
  function pick() {
    const v = decisionView(g, { phase: 'action', side: 'runner', options: [...g['basics']('runner')] })
    return rank(context({ ...v, decklist: { apocalypse: 3 } }, 'hard', {}, { hedge_fund: 8 }))!.action
  }
  assert.equal(pick().server, 'archives')
  g.flags['success:archives'] = 1
  g.runner.clicks = 1
  assert.equal(pick().id, 'apocalypse')
})

test('Adam can reserve two clicks for one stop but not a second protected layer', () => {
  const g = fixture(undefined, 'adam_compulsive_hacker')
  put(g, 'always_be_running')
  rez(g, 'ice_wall')
  const x = context(g.project('runner'), 'hard', {})
  const hq = x.server('hq')!, ice = hq.ice[0], pool = breakPool(x)
  assert.equal(openIce(x, ice, hq, 1, 10, pool), undefined)
  assert.equal(openIce(x, ice, hq, 4, 10, pool)?.clicks, 2)
  assert.equal(openIce(x, ice, hq, 2, 10, pool), undefined)
  g.active = 'corp'
  function contest() {
    const defense = context(g.project('corp'), 'hard', {})
    return serverDefense(defense, defense.server('hq')!, 10)
  }
  assert.equal(contest().stop, false)
  rez(g, 'ice_wall')
  assert.equal(contest().stop, true)
})

test('Nexus forecasts the trace with link and Power Tap, once, respecting Guard', () => {
  const g = fixture(undefined, 'sunny_lebeau_security_specialist')
  put(g, 'security_nexus')
  put(g, 'power_tap')
  rez(g, 'ice_wall')
  rez(g, 'guard')
  g.corp.credits = 4
  const x = context(g.project('runner'), 'hard', {})
  const hq = x.server('hq')!, [wall, guard] = hq.ice, pool = breakPool(x)
  assert.equal(openIce(x, guard, hq, 3, 5, pool), undefined)
  assert.equal(openIce(x, wall, hq, 3, 4, pool), undefined)
  assert.equal(openIce(x, wall, hq, 3, 5, pool)?.cost, 1)
  assert.equal(openIce(x, wall, hq, 3, 5, pool), undefined)
})

test('A facedown card is not a program for a Simulchip sacrifice on either seat', () => {
  const g = fixture(undefined, 'apex_invasive_predator', true)
  play(g.installFacedown([add(g, 'faust')], g.runner.identity))
  put(g, 'simulchip')
  add(g, 'corroder', 'discard')
  rez(g, 'eli_1_0', 'rd')
  rez(g, 'ice_wall', 'hq')
  for (const side of ['corp', 'runner'] as const) {
    const x = context(g.project(side), 'hard', {})
    const site = x.server('hq')!
    assert.ok(!openIce(x, site.ice[0], site, 1, 12)?.install)
    const rd = x.server('rd')!
    assert.equal(bioroidClicks(x, rd, rd.ice[0], 12)?.single, 2)
  }
})
