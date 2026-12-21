import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import { fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function encounter(g: Match) {
  step(g, 'credit')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'continue')
}

function choose(g: Match, answer: number | string) {
  const action = g.project(g.actingSeat).actions.find(a => (a.mode ?? a.label) === answer)
  assert.ok(action, 'Missing choice ' + answer)
  g.apply(g.actingSeat, action.key)
}

test('Otoroshi resumes a direct remote access at both the Gagarin fee and the Bellona steal cost', () => {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  identity(g, 'gagarin_deep_space_expanding_the_horizon')
  const agenda = install(g, 'bellona', 'new')
  live(g, 'otoroshi', 'rd')
  encounter(g)
  step(g, 'select', agenda)
  choose(g, 3)
  choose(g, 'access')
  assert.equal(g.runner.credits, 6, 'Access avoids the three-credit payment to Otoroshi')

  const decline = reopen(g)
  choose(decline, 'No')
  assert.equal(decline.runner.credits, 6)
  assert.equal(decline.run!.accessed, 0)
  assert.equal(decline.run!.phase, 'movement')

  const paid = reopen(g)
  choose(paid, 'Yes')
  assert.equal(paid.runner.credits, 5)
  assert.equal(paid.run!.accessed, 1)
  for (const steal of [false, true]) {
    const resumed = reopen(paid)
    choose(resumed, steal ? 'Steal Bellona · 5₡' : 'Leave card')
    assert.equal(resumed.runner.credits, steal ? 0 : 5)
    assert.equal(resumed.runner.scored.some(p => p.uid === agenda.uid), steal)
    assert.equal(resumed.run!.accessed, 1)
    assert.equal(resumed.run!.phase, 'movement')
  }
})

test('Mycoweb with Chromatophores resumes each nested sentry choice and cannot target itself as another code gate', () => {
  let g = fixture(true)
  g.active = 'runner'
  start(g)
  const ice = live(g, 'mycoweb', 'rd')
  install(g, 'chromatophores')
  live(g, 'hunter', 'hq')
  const wall = install(g, 'ice_wall', 'archives')
  encounter(g)
  choose(g, 'decline')
  step(g, 'select', ice)
  choose(g, 2)

  g = reopen(g)
  step(g, 'select', ice)
  g = reopen(g)
  choose(g, 1)
  g = reopen(g)
  const credits = g.corp.credits
  step(g, 'select', wall)
  assert.equal(g.installed('corp').find(p => p.uid === wall.uid)?.rezzed, true)
  assert.equal(g.corp.credits, credits)
  assert.equal(g.run!.flags.resolved, 6)
  assert.equal(g.run!.phase, 'movement')
})
