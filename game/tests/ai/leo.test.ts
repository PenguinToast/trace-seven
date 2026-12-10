import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import { blocksByClicks } from '../../ai/corp/defense.ts'
import { bioroidCost } from '../../ai/corp/leo.ts'
import { agendaRoom } from '../../ai/corp/scoring.ts'
import { observeDecision } from '../../ai/memory.ts'
import type { Match } from '../../engine.ts'
import { fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture as position, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function attack(g: Match, server: string, budget: number) {
  identity(g, 'leo_construction_labor_solutions')
  install(g, 'carmen')
  g.runner.credits = budget
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  if (g.actingSeat === 'corp') step(g, 'select')
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!
  g.apply('runner', run.key)
  const memory = {}
  for (let i = 0; g.run && i < 20; i++) {
    const v = g.project(g.actingSeat)
    const key = v.side === 'corp' ? choose(v, 'hard', memory) :
      (v.actions.find(a => a.dynamic === 'auto-pump-and-break') ??
       v.actions.find(a => a.kind === 'continue') ?? v.actions[0]).key
    g.apply(v.side, key)
  }
  assert.ok(!g.run)
}

test('LEO keeps expensive central ice after collecting its tax on an ordinary run', () => {
  const g = fixture(), inner = live(g, 'ansel_2_0', 'rd')
  attack(g, 'rd', 15)
  assert.equal(inner.zone, 'installed')
  assert.equal(g.runner.credits, 9)
  assert.ok(g.project('runner').events?.some(e => e.kind === 'successfulRun'))
})

test('LEO waits for both layers to tax the Runner, then sacrifices cheaper ice to save an agenda', () => {
  const g = fixture(), agenda = install(g, 'project_ingatan', 'new')
  const inner = live(g, 'ansel_2_0', agenda.server)
  const outer = install(g, 'bumi_1_0', agenda.server)
  // At the first approach LEO can trash Ansel instead of rezzing Bumi.
  attack(g, agenda.server!, 10)
  assert.equal(g.runner.credits, 0)
  assert.equal(agenda.zone, 'installed')
  assert.equal(inner.zone, 'installed')
  assert.equal(outer.zone, 'discard')
})

function scoringPosition() {
  const g = position('leo_construction_labor_solutions')
  g.goal = 7
  g.active = 'corp'
  g.corp.clicks = 3
  const f = add(g, 'melies_city_luxury_line')
  g.runner.extraPoints = g.goal - 3
  g.check()
  function forecast(site: string) {
    const v = decisionView(g, { phase: 'action', side: 'corp', options: [...g['basics']('corp')] })
    const x = observeDecision(v, 'hard', {}, { cleaver: 1, sure_gamble: 8 })
    return { x, s: x.server(site)!, agenda: x.face(f.uid)! }
  }
  return { g, forecast }
}

test('One Simulchip reload opens Brân once. LEO needs a second bioroid to force another pass.', () => {
  const { g, forecast } = scoringPosition()
  const site = rez(g, 'bran_1_0', 'new').server!
  put(g, 'simulchip')
  put(g, 'propeller').counters.power = 1
  const score = () => {
    const { x, s, agenda } = forecast(site)
    return agendaRoom(x, s, agenda).score
  }
  assert.ok(score() < 0)
  put(g, 'bumi_1_0', site)
  assert.ok(score() > 0)
  add(g, 'cleaver', 'discard').faceup = true
  assert.ok(score() < 0)
})

test('LEO keeps the cheaper click barrier when the Runner can pay through the expensive ice', () => {
  const { g, forecast } = scoringPosition()
  const site = rez(g, 'bran_1_0', 'new').server!
  rez(g, 'ansel_2_0', site)
  put(g, 'carmen')
  put(g, 'offworld_office', site)
  const { x, s } = forecast(site)
  assert.ok(bioroidCost(x, s, s.ice[1]) < bioroidCost(x, s, s.ice[0]))
  put(g, 'self_modifying_code')
  const after = forecast(site)
  assert.equal(blocksByClicks(after.x, after.s, after.agenda, 20), false)
})

test('Stealing requires breaking Ansel’s access lock even when a run can reach the server', () => {
  const { g, forecast } = scoringPosition()
  const site = rez(g, 'ansel_1_0', 'new').server!
  rez(g, 'ansel_1_0', site)
  rez(g, 'mercia_b4ll4rd', site)
  const { x, s, agenda } = forecast(site)
  assert.equal(blocksByClicks(x, s, agenda, 0), true)
  put(g, 'malandragem')
  const after = forecast(site)
  assert.equal(blocksByClicks(after.x, after.s, after.agenda, 0), false)
})
