import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Difficulty } from '../../ai.ts'
import type { Match } from '../../engine.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function playUntil(g: Match, done: () => boolean, level: Difficulty = 'hard') {
  const memory = { corp: {}, runner: {} }
  for (let i = 0; !done() && !g.winner && i < 25; i++) {
    const side = g.actingSeat
    g.apply(side, choose(g.project(side), level, memory[side]))
  }
  assert.ok(done(), g.project('corp').log.slice(-12).join('\n'))
}

test('IP Enforcement spends one tag to recover and score with two advances and no Holo Man', () => {
  const g = fixture()
  const target = add(g, 'oracle_thinktank')
  g.move(target, 'scored', 'runner')
  g.move(add(g, 'offworld_office'), 'scored', 'runner')
  add(g, 'ip_enforcement')
  g.runner.tags = 2
  start(g)
  playUntil(g, () => g.corp.scored.includes(target))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.points, 2)
  assert.equal(g.corp.points, 1)
  assert.equal(g.turn, 1)
})

test('Nanomanagement supplies the missing click to advance after Flood the Market', () => {
  const g = fixture()
  for (let i = 0; i < 4; i++) {
    const ice = install(g, 'drafter', 'new')
    if (i < 3) install(g, 'tiered_subscription', ice.server)
  }
  const target = add(g, 'send_a_message')
  add(g, 'nanomanagement')
  add(g, 'flood_the_market')
  g.corp.credits = 8
  start(g)
  playUntil(g, () => g.corp.scored.includes(target))
  assert.equal(g.turn, 1)
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.points, 3)
})

test('Apprentice can score with Flood the Market when the defended remotes already suffice', () => {
  const g = fixture()
  for (let i = 0; i < 5; i++) {
    const ice = install(g, 'drafter', 'new')
    if (i < 4) install(g, 'tiered_subscription', ice.server)
  }
  const target = add(g, 'send_a_message')
  add(g, 'flood_the_market')
  g.corp.credits = 8
  start(g)
  playUntil(g, () => g.corp.scored.includes(target), 'easy')
  assert.equal(g.turn, 1)
  assert.equal(g.corp.points, 3)
})

function attack(g: Match, server: string) {
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!
  g.apply('runner', run.key)
  playUntil(g, () => !g.run)
}

function runnerTurn(g: Match) {
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  playUntil(g, () => g.actingSeat === 'runner' && g.project('runner').phase === 'action')
}

test('B-1001 saves the tag on an empty Archives run to deny the next R&D breach', () => {
  const g = fixture()
  live(g, 'b_1001')
  runnerTurn(g)
  g.runner.tags = 1
  attack(g, 'archives')
  assert.equal(g.runner.tags, 1)
  attack(g, 'rd')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.project('runner').events!.filter(e => e.kind === 'successfulRun').length, 1)
})

test('Event Horizon collects the break cost before sacrificing itself to save an agenda', () => {
  const g = fixture()
  const agenda = install(g, 'project_ingatan', 'new')
  const ice = live(g, 'event_horizon', agenda.server)
  install(g, 'carmen')
  runnerTurn(g)
  const budget = g.runner.credits
  attack(g, agenda.server!)
  assert.ok(g.runner.credits < budget)
  assert.equal(agenda.zone, 'installed')
  assert.equal(ice.zone, 'discard')
})
