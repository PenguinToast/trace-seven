import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

// Both cards cost four to rez. The public list leaves either possible
// on either central. Seven credits can pay to stop only one run.
const guards = ['bastion', 'guard', 'bastion', 'bastion', 'guard', 'guard']
function contest(via = 'diversion_of_funds', ice = guards) {
  const g = fixture('weyland_consortium_building_a_better_world')
  const list: Record<string, number> = { hedge_fund: 3, priority_requisition: 3 }
  for (const id of ice) list[id] = (list[id] ?? 0) + 1
  const rd = put(g, ice[0], 'rd')
  const hq = put(g, ice[1], 'hq')
  g.corp.deck.length = 0
  for (const id of [...ice.slice(3), 'priority_requisition', 'priority_requisition',
    'priority_requisition', ...ice.slice(2, 3), 'hedge_fund']) add(g, id, 'deck')
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  const event = add(g, via)
  for (const id of ['disrupter', 'disrupter', 'surfer', 'surfer']) add(g, id)
  g.corp.credits = 7
  g.runner.credits = 6
  g.runner.clicks = 3
  const m: Memory = {}, runner = hardPilot(g, 'runner', list, m)
  function offer() {
    const options = g['clickActions']('runner')
    return { options, v: decisionView(g, { side: 'runner', phase: 'action', options }) }
  }
  function pick() {
    return rank(context(offer().v, 'hard', m, list))!
  }
  function act(rez: boolean) {
    const { v, options } = offer()
    const chosen = decide(v, 'hard', m, list)
    play(options[v.actions.indexOf(chosen.action)].exec!(), d => {
      if (d.side === 'runner') return runner(d)
      const i = d.options.findIndex(t => t.kind === 'rez')
      return rez && i >= 0 ? i : next(d)
    })
    return chosen
  }
  return { g, rd, hq, event, pick, act }
}

test('A real rez on R&D opens HQ for Diversion of Funds on the two remaining clicks', () => {
  const { g, rd, hq, event, act } = contest()
  const probe = act(true)
  assert.equal(probe.action.server, 'rd')
  assert.equal(probe.pressure?.server, 'hq')
  assert.equal(probe.pressure?.via, event.id)
  assert.equal(probe.pressure?.probability, 1)
  assert.equal(rd.rezzed, true)
  assert.equal(g.corp.credits, 3)
  assert.equal(g.runner.clicks, 2)
  const finish = act(true)
  assert.equal(finish.action.id, event.id)
  assert.ok(!hq.rezzed)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.credits, 8)
})

test('Hidden ice assignments do not affect the probe and a declined rez leaves the second guard funded', () => {
  const { g, pick, act, rd, event } = contest()
  assert.deepEqual(pick(), contest(event.id, [guards[1], guards[0], ...guards.slice(2)]).pick())
  const first = act(false)
  assert.ok(first.pressure)
  assert.ok(!rd.rezzed)
  assert.equal(g.corp.credits, 7)
  const followup = pick()
  assert.equal(followup.pressure, undefined)
  assert.notEqual(followup.action.id, event.id)
})

test('Pressure can target R&D and preserve a multiaccess event until after a rez on HQ', () => {
  const { g, hq, act } = contest('the_makers_eye')
  const first = act(true)
  assert.equal(first.action.server, 'hq')
  assert.equal(first.pressure?.server, 'rd')
  assert.equal(hq.rezzed, true)
  assert.equal(act(true).action.id, 'the_makers_eye')
  assert.equal(g.runner.scored.length, 1)
})

test('Two different installed ice cannot both be the sole expensive copy', () => {
  const only = contest('diversion_of_funds', ['guard', 'ice_wall'])
  assert.equal(only.pick().pressure, undefined)
  const mixed = contest('diversion_of_funds', [...guards, 'ice_wall'])
  // Only two expensive layers exhaust this bank. Drawing one leaves
  // five expensive copies among the remaining six possibilities.
  const p = mixed.pick().pressure!.probability
  assert.ok(Math.abs(p - 6 / 7 * 5 / 6) < 1e-8)
  mixed.hq.marks.runnerSeen = 1
  assert.ok(Math.abs(mixed.pick().pressure!.probability - 5 / 6) < 1e-8)
})

test('Pressure requires a vulnerable Corp bank and enough clicks for the proposed follow-up', () => {
  const { g, pick } = contest()
  for (const bank of [0, 8]) {
    g.corp.credits = bank
    assert.equal(pick().pressure, undefined)
  }
  g.corp.credits = 7
  g.runner.clicks = 2
  assert.notEqual(pick().pressure?.via, 'diversion_of_funds')
  g.runner.clicks = 1
  assert.equal(pick().pressure, undefined)
})

test('The choice after a rez can change with the bank it leaves', () => {
  const { pick, act } = contest('diversion_of_funds', ['lotus_field', 'guard', 'guard', 'guard', 'bastion', 'bastion'])
  const first = pick()
  assert.equal(first.action.server, 'rd')
  const route = (ice: string) => first.contingent?.find(b => b.observation === ice)?.path
  // Taking three credits is better than access. With two left, keep
  // the card and spend one click instead of two on the next breach.
  assert.deepEqual(route('guard'), ['diversion_of_funds'])
  assert.deepEqual(route('lotus_field'), ['run hq'])
  act(true)
  assert.equal(pick().action.server, 'hq')
  assert.equal(pick().action.kind, 'run')
})

test('Revealing an unaffordable follow-up guard leaves the credit denial value unchanged', () => {
  const { pick, hq } = contest()
  const blind = pick()
  hq.marks.runnerSeen = 1
  const known = pick()
  assert.equal(blind.pressure?.probability, 1)
  assert.deepEqual(known.pressure, blind.pressure)
  assert.ok(Math.abs(known.score - blind.score) < 1e-9)
})
