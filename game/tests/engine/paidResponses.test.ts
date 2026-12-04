import assert from 'node:assert/strict'
import test from 'node:test'
import { add, agenda, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function afterDiscard(root?: string) {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  const ship = install(g, 'stoneship_chart_room')
  if (root) install(g, root, 'new')
  step(g, 'end-turn')
  step(g, 'continue') // Decline Stoneship after discarding.
  if (root) step(g, 'continue') // Pass before the mandatory draw.
  return { g, ship }
}

test('after a carried pass, Stoneship can draw between clicks without a hold or an extra pass', () => {
  const { g, ship } = afterDiscard()
  const opening = g.project('runner').responses![0]
  assert.equal(opening.card, ship.uid)
  step(g, 'credit')
  const before = g.frame()
  const size = g.runner.hand.length
  assert.equal(before.corp.decision, 'corp')
  assert.equal(before.runner.holding, false)
  assert.equal(before.corp.responses, undefined)
  assert.equal(before.spectator!.responses, undefined)
  assert.equal(before.omni!.responses, undefined)
  assert.throws(() => g.apply('runner', opening.key), /stale/)
  assert.deepEqual(g.frame(), before)
  const input = g.record('runner', before.runner.responses![0].key)
  assert.equal(ship.zone, 'discard')
  assert.equal(g.runner.hand.length, size + 2)
  assert.equal(g.corp.clicks, 2)
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.project('corp').phase, 'action')
  assert.equal(g.project('runner').responses, undefined)
  assert.equal(g.frame().reversible, false)
  const replay = afterDiscard().g
  step(replay, 'credit')
  replay.resume('runner', input)
  assert.equal(replay.recoveryDigest(), g.recoveryDigest())
})

test('Respond takes priority immediately, and passing without acting closes the window', () => {
  const { g, ship } = afterDiscard('nico_campaign')
  const before = g.project('corp')
  const rez = before.actions.find(a => a.kind === 'rez')!
  g.apply('runner', 'respond')
  assert.equal(g.actingSeat, 'runner')
  assert.equal(g.project('runner').phase, 'response')
  assert.ok(g.project('runner').actions.some(a => a.card === ship.uid))
  assert.throws(() => g.apply('corp', rez.key), /stale/)
  step(g, 'continue')
  assert.equal(ship.zone, 'installed')
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.project('corp').phase, 'action')
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'rez'))
  assert.throws(() => g.apply('runner', 'respond'), /closed/)
})

test('Stoneship resolves before the next Corp click without probing a facedown root', () => {
  const asset = afterDiscard('nico_campaign').g
  const agenda = afterDiscard('offworld_office').g
  const same = () => {
    for (const seat of ['runner', 'spectator'] as const) assert.deepEqual(asset.project(seat), agenda.project(seat))
  }
  same()
  for (const g of [asset, agenda]) {
    g.apply('runner', g.project('runner').responses![0].key)
    assert.equal(g.actingSeat, 'corp')
    assert.equal(g.project('corp').phase, 'action')
    assert.equal(g.project('runner').responses, undefined)
    assert.equal(g.runner.hand.length, 7)
  }
  same()
  // The draw returned priority to the Corp. They can rez or take a click.
  step(asset, 'rez')
  assert.equal(asset.corp.clicks, 3)
  step(agenda, 'credit')
  assert.equal(agenda.corp.clicks, 2)
})

test('an active paid play, hold or manual stop that lands first protects first priority', () => {
  for (const first of ['rez', 'hold', 'stop/response/always', 'windows']) {
    const { g, ship } = afterDiscard('nico_campaign')
    const draw = g.project('runner').responses![0].key
    if (first === 'rez') step(g, 'rez')
    else {
      g.apply('corp', first)
      assert.equal(g.actingSeat, 'corp')
      assert.equal(g.project('corp').phase, 'response')
      assert.equal(g.project('runner').responses, undefined)
      assert.throws(() => g.apply('runner', 'respond'), /closed/)
    }
    assert.throws(() => g.apply('runner', draw), /closed|stale/)
    assert.equal(ship.zone, 'installed')
    assert.equal(g.corp.clicks, 3)
  }
})

test('a recorded first-priority stop resumes its pending response and rechecks an intervening rez', () => {
  for (const first of ['continue', 'rez']) {
    const { g, ship } = afterDiscard('nico_campaign')
    const control = g.project('runner').responses![0].key
    g.resume('runner', { control, route: [['reset/corp', false], ['split/corp', false], ['corp/response', true]] })
    assert.equal(g.project('corp').responding, 'runner')
    assert.equal(ship.zone, 'installed')
    step(g, first)
    if (first === 'continue') {
      assert.equal(ship.zone, 'discard')
      assert.equal(g.runner.hand.length, 7)
    } else {
      assert.equal(g.actingSeat, 'runner')
      assert.ok(g.project('runner').actions.some(a => a.card === ship.uid))
      step(g, 'continue')
      assert.equal(ship.zone, 'installed')
      assert.equal(g.runner.hand.length, 5)
    }
  }
})

test('off-turn play preserves modes, costs and follow-up choices, even after an automatic pass', () => {
  const g = fixture()
  const lunch = install(g, 'no_free_lunch')
  const smc = install(g, 'self_modifying_code')
  g.runner.tags = 1
  g.apply('runner', 'stop/response/pass')
  start(g)
  const balance = g.runner.credits
  const modes = g.project('runner').responses!.filter(a => a.card === lunch.uid)
  assert.equal(new Set(modes.map(a => a.key)).size, 2)
  g.apply('runner', modes.find(a => a.abilityMode === 'remove-tag')!.key)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, balance)
  step(g, 'credit')
  g.apply('runner', g.project('runner').responses!.find(a => a.card === smc.uid)!.key)
  assert.equal(g.runner.credits, balance - 2)
  assert.equal(smc.zone, 'discard')
  assert.equal(g.actingSeat, 'runner')
  assert.equal(g.project('runner').phase, 'choice')
  assert.equal(g.project('runner').stops?.response, 'pass')
  assert.equal(g.project('corp').responses, undefined)
  assert.throws(() => g.apply('corp', 'respond'), /closed/)
})

test('Corp can recycle before a Runner click without gaining a score, normal ice rez or click action', () => {
  const g = fixture()
  g.active = 'runner'
  const doctor = live(g, 'spin_doctor')
  const hedge = add(g, 'hedge_fund', 'discard')
  agenda(g, 'offworld_office')
  install(g, 'palisade', 'rd')
  start(g)
  const offers = g.project('corp').responses!
  assert.deepEqual(offers.map(a => a.card), [doctor.uid])
  g.apply('corp', offers[0].key)
  assert.equal(g.actingSeat, 'corp')
  assert.equal(g.runner.clicks, 4)
  assert.ok(g.project('corp').actions.some(a => a.card === hedge.uid))
  step(g, 'select', hedge)
  assert.equal(hedge.zone, 'deck')
})
