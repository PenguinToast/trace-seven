import assert from 'node:assert/strict'
import test from 'node:test'
import { choose } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import { fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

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
