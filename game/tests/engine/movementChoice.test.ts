import assert from 'node:assert/strict'
import test from 'node:test'
import { reopen } from './restore.ts'
import { add, fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function run({ corpPause = true, movement = 'smart' } = {}) {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  identity(g, 'arissana_rocha_nahu_street_artist')
  for (const p of g.runner.hand.slice()) g.move(p, 'deck')
  add(g, 'rising_tide')
  install(g, 'trickster_taka').counters.credit = 1
  install(g, 'the_twinning')
  live(g, 'spin_doctor')
  add(g, 'hedge_fund', 'discard')
  step(g, 'credit')
  g.runner.credits = 1
  if (corpPause) g.apply('corp', 'stop/movement/always')
  if (movement !== 'smart') g.apply('runner', 'stop/movement/' + movement)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  return g
}

test('Smart allows an install and a boost before the Runner commits to approaching', () => {
  const g = run({ corpPause: false })
  assert.equal(g.project('runner').movementChoice?.state, 'open')
  step(g, 'ability')
  step(g, 'select')
  const r = reopen(g)
  step(r, 'ability')
  assert.equal(r.rig.find(p => p.id === 'the_twinning')!.counters.power, 1)
  assert.equal(r.project('runner').movementChoice?.state, 'open')
  step(r, 'continue')
  assert.equal(r.project('runner').movementChoice, undefined)
  assert.equal(r.project('corp').window, 'approach-server')
  step(r, 'continue')
  assert.ok(r.run?.successful)
})

test('Neither queued choice reveals itself until the Corp passes, even after restoring the game', () => {
  const a = run(), b = run()
  for (const g of [a, b]) {
    const planned = g.project('corp').prepare!.actions.find(o => o.id === 'spin_doctor')!
    g.applyTiming({ side: 'corp', settings: { prepared: planned.key } })
    assert.ok(g.project('corp').prepared)
  }
  const approach = a.project('runner').actions.find(o => o.passOnApproach)!
  a.apply('runner', approach.key, { passOnApproach: true })
  step(b, 'jack-out')
  for (const seat of ['corp', 'spectator', 'omni'] as const) {
    assert.deepEqual(a.project(seat), b.project(seat))
    assert.equal(a.project(seat).movementChoice, undefined)
  }
  for (const [g, choice] of [[a, 'continue'], [b, 'jack-out']] as const) {
    assert.equal(g.preparedSide, undefined)
    for (const game of [g, reopen(g)]) {
      assert.equal(game.project('corp').window, 'movement')
      assert.deepEqual(game.project('runner').movementChoice, { state: 'queued', choice })
      assert.equal(game.project('runner').prepare, undefined)
      step(game, 'continue')
      assert.equal(game.frame().reversible, false)
      assert.equal(game.project('runner').movementChoice, undefined)
      // The quoted Approach & pass also covered Arissana at the server.
      if (choice === 'continue') {
        assert.equal(game.actingSeat, 'corp')
        assert.equal(game.project('corp').window, 'approach-server')
        step(game, 'continue')
        assert.ok(game.run?.successful)
      } else assert.equal(game.run, undefined)
    }
  }
})

test('A Corp play cancels both parts of Approach & pass', () => {
  const g = run()
  g.apply('runner', g.project('runner').actions.find(o => o.passOnApproach)!.key, { passOnApproach: true })
  step(g, 'ability')
  step(g, 'choice')
  step(g, 'continue')
  assert.deepEqual(g.project('runner').movementChoice, { state: 'interrupted', choice: 'continue', id: 'spin_doctor' })
  step(g, 'continue')
  assert.equal(g.project('runner').window, 'approach-server')
  assert.ok(g.project('runner').actions.some(o => o.kind === 'ability'))
})

test('An interrupted jack-out is canceled before the Corp selects targets and the Runner can reconsider', () => {
  const g = run()
  step(g, 'jack-out')
  step(g, 'ability')
  const interrupted = { state: 'interrupted', choice: 'jack-out', id: 'spin_doctor' }
  for (const game of [g, reopen(g)]) {
    assert.deepEqual(game.project('runner').movementChoice, interrupted)
    step(game, 'choice')
    assert.ok(game.project('runner').prepare?.actions.some(o => o.kind === 'ability'))
    step(game, 'continue')
    const v = game.project('runner')
    assert.deepEqual(v.movementChoice, interrupted)
    assert.ok(v.actions.some(o => o.kind === 'ability'))
    step(game, 'continue')
    // The Corp has already passed. This time go straight to 6.9.4e.
    assert.equal(game.project('runner').window, 'approach-server')
    assert.equal(game.project('runner').movementChoice, undefined)
  }
})

test('Explicit movement policies retain their separate pass and never reopen abilities after both passes', () => {
  for (const movement of ['able', 'always', 'pass']) {
    const g = run({ movement })
    if (movement !== 'pass') {
      assert.equal(g.project('runner').window, 'movement')
      step(g, 'continue')
    }
    assert.equal(g.project('corp').window, 'movement')
    step(g, 'continue')
    const v = g.project('runner')
    assert.equal(v.movementChoice, undefined)
    assert.deepEqual(v.actions.map(a => a.kind), ['continue', 'jack-out'])
  }
})

test('Losing the attacked remote cancels queued movement but preserves paid priority', () => {
  for (const choice of ['continue', 'jack-out'] as const) {
    const g = fixture(true)
    g.active = 'runner'
    start(g)
    const doctor = live(g, 'spin_doctor')
    add(g, 'hedge_fund', 'discard')
    const smc = install(g, 'self_modifying_code')
    g.corp.badPub = 2
    step(g, 'credit')
    g.apply('corp', 'stop/movement/always')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === doctor.server)!.key)
    step(g, choice)
    step(g, 'ability', doctor)
    for (const game of [g, reopen(g)]) {
      assert.equal(game.project('runner').movementChoice, undefined)
      step(game, 'choice')
      step(game, 'continue')
      const v = game.project('runner')
      assert.equal(v.window, 'movement')
      assert.ok(v.actions.some(a => a.card === smc.uid))
      assert.ok(!v.actions.some(a => a.kind === 'jack-out'))
      const run = game.run!
      step(game, 'continue')
      assert.equal(game.run, undefined)
      assert.ok(!run.flags['approach:' + run.server])
      assert.ok(!run.successful)
    }
  }
})
