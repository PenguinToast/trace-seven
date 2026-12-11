import assert from 'node:assert/strict'
import test from 'node:test'
import { recommend } from '../../ai.ts'
import { fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('A boost after the last click can spend a hosted credit and charge The Twinning across recovery', () => {
  const g = fixture()
  g.active = 'runner'
  start(g)
  const tide = install(g, 'rising_tide')
  install(g, 'the_twinning')
  install(g, 'mantle')
  g.runner.clicks = 1
  g.apply('runner', 'funding')
  step(g, 'credit')
  const v = g.project('runner')
  assert.equal(v.runner.clicks, 0)
  assert.ok(v.actions.some(a => a.card === tide.uid && a.secondary))
  assert.equal(recommend(v)?.action.kind, 'end-turn')
  const strength = g.strength(tide)
  step(g, 'ability', tide)
  assert.ok(g.project('runner').funding)
  const restored = reopen(g)
  for (const game of [g, restored]) {
    step(game, 'choice')
    assert.equal(game.rig.find(p => p.id === 'the_twinning')!.counters.power, 1)
    assert.equal(game.rig.find(p => p.id === 'mantle')!.counters.credit, 0)
    assert.equal(game.strength(game.rig.find(p => p.uid === tide.uid)!), strength)
    assert.equal(game.runner.credits, v.runner.credits)
    assert.ok(game.project('runner').actions.some(a => a.kind === 'end-turn'))
  }
  assert.deepEqual(restored.frame(), g.frame())
})

test('A Runner can request a boost during the Corp turn without forcing a Smart stop', () => {
  const g = fixture()
  start(g)
  const tide = install(g, 'rising_tide')
  const twinning = install(g, 'the_twinning')
  install(g, 'mantle')
  step(g, 'credit')
  assert.equal(g.actingSeat, 'corp')
  const ability = g.project('runner').responses!.find(a => a.card === tide.uid)!
  assert.ok(ability.secondary)
  g.apply('runner', ability.key)
  assert.equal(twinning.counters.power, 1)
  assert.equal(g.actingSeat, 'corp')
})

test('An expiring boost alone adds no Smart stops before access', () => {
  const g = fixture()
  g.active = 'runner'
  start(g)
  install(g, 'rising_tide')
  step(g, 'credit')
  step(g, 'run')
  assert.equal(g.project('runner').movementChoice?.state, 'open')
  step(g, 'continue')
  assert.equal(g.project('runner').phase, 'access')
})
