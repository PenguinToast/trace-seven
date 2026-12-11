import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Action } from '../../types.ts'
import { reopen } from './restore.ts'
import { add, fixture, install, live, scored, start, step } from '../rulings/corpRulingsHelpers.ts'

function setup() {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  return g
}

function play(g: Match, find: (a: Action) => boolean, passOnApproach?: boolean) {
  const v = g.project(g.actingSeat)
  const o = v.actions.find(find)
  assert.ok(o, v.phase + ' / ' + v.actions.map(a => a.label).join(', '))
  return g.apply(v.side, o.key, passOnApproach ? { passOnApproach } : undefined)
}

function approach(g: Match, passOnApproach = false) {
  step(g, 'credit')
  play(g, a => a.kind === 'run' && a.server === 'rd')
  play(g, a => a.kind === 'continue', passOnApproach)
}

test('Mitra can be interrupted before the first ice and used at the next, without exposing the swap early', () => {
  const g = setup()
  const mitra = live(g, 'mitra_aman', 'rd')
  const inner = install(g, 'palisade', 'rd')
  install(g, 'palisade', 'rd')
  add(g, 'diviner')
  const nico = install(g, 'nico_campaign', 'new')
  install(g, 'rising_tide')
  g.apply('runner', 'stop/initiation/always')
  step(g, 'credit')
  play(g, a => a.kind === 'run' && a.server === 'rd')
  step(g, 'continue')
  assert.equal(g.project('corp').earlyChoice?.id, mitra.id)
  step(g, 'rez', nico)
  const credits = g.corp.credits
  const decline = reopen(g)
  assert.equal(play(g, a => a.answer === true), 'deferred')
  play(decline, a => a.answer === false)
  assert.deepEqual(g.project('runner'), decline.project('runner'))
  assert.deepEqual(reopen(g).project('corp'), g.project('corp'))
  assert.equal(mitra.zone, 'installed')
  assert.equal(g.corp.credits, credits)
  play(g, a => a.dynamic === 'pump')
  step(g, 'continue')
  assert.equal(g.project('corp').earlyChoice?.state, 'interrupted')
  play(g, a => a.answer === false)
  assert.equal(g.project('corp').window, 'approach-ice')
  step(g, 'continue')
  step(g, 'continue')
  assert.equal(g.project('corp').window, 'inward')
  assert.equal(g.project('corp').earlyChoice?.id, mitra.id)
  assert.equal(g.project('runner').phase, 'movement')
  assert.equal(g.project('spectator').phase, 'movement')
  assert.ok(!g.project('corp').actions.some(a => a.kind === 'select'))
  play(g, a => a.answer === true)
  assert.equal(g.run!.ice, inner)
  assert.equal(mitra.zone, 'discard')
  assert.equal(g.corp.credits, credits + 3)
  play(g, a => a.kind === 'select' && a.id === 'diviner')
  assert.equal(g.run!.ice!.id, 'diviner')
})

test('Manegarm quotes newly affordable costs and keeps each answer private until both pass, including after reload', () => {
  const g = setup()
  live(g, 'manegarm_skunkworks', 'rd')
  install(g, 'no_free_lunch')
  g.runner.credits = 2
  g.apply('corp', 'stop/approach-server/always')
  approach(g)
  assert.equal(g.project('runner').earlyChoice?.state, 'open')
  assert.equal(g.project('runner').actions.some(a => a.mode === 'pay'), false)
  assert.equal(g.project('corp').phase, 'approach-server')
  play(g, a => a.kind === 'ability' && a.id === 'no_free_lunch')
  const pay = reopen(g), end = reopen(g)
  for (const [game, mode] of [[pay, 'pay'], [end, 'end']] as const) {
    assert.equal(play(game, a => a.mode === mode), 'deferred')
    assert.equal(game.runner.credits, 6)
    assert.equal(game.project('runner').earlyChoice?.state, 'queued')
  }
  for (const seat of ['corp', 'spectator', 'omni'] as const) {
    assert.equal(pay.project(seat).earlyChoice, undefined)
    assert.deepEqual(pay.project(seat), end.project(seat))
  }
  for (const game of [pay, reopen(pay)]) {
    step(game, 'continue')
    assert.equal(game.frame().reversible, false)
    assert.equal(game.runner.credits, 1)
    assert.equal(game.project('runner').earlyChoice, undefined)
    assert.ok(game.run?.successful)
  }
  step(end, 'continue')
  assert.equal(end.run, undefined)
  assert.equal(end.runner.credits, 6)
})

test('A prepared rez cancels the answer before the trigger and shows the revealed card', () => {
  const g = setup()
  live(g, 'manegarm_skunkworks', 'rd')
  install(g, 'charlotte_cacador', 'new')
  approach(g)
  const rez = g.project('corp').prepare!.actions.find(a => a.kind === 'rez')!
  g.applyTiming({ side: 'corp', settings: { prepared: rez.key } })
  const before = g.runner.credits
  assert.equal(play(g, a => a.mode === 'pay'), 'deferred')
  for (const game of [g, reopen(g)]) {
    assert.equal(game.runner.credits, before)
    const intent = game.project('runner').earlyChoice!
    assert.equal(intent.state, 'interrupted')
    assert.equal(intent.interruptedBy, 'charlotte_cacador')
    if (game.actingSeat === 'corp') step(game, 'continue')
    assert.equal(play(game, a => a.mode === 'end'), undefined)
    assert.equal(game.run, undefined)
  }
})

test('Anoetic Void can refill HQ before answering and pays only after the Runner declines to act again', () => {
  const g = setup()
  live(g, 'anoetic_void', 'rd')
  install(g, 'spin_doctor', 'new')
  install(g, 'rising_tide')
  for (const p of g.corp.hand.slice()) g.move(p, 'deck')
  g.corp.credits = 5
  g.apply('runner', 'stop/approach-server/always')
  approach(g)
  step(g, 'continue')
  const v = g.project('corp')
  assert.equal(v.earlyChoice?.state, 'open')
  assert.deepEqual(v.actions.filter(a => a.kind === 'choice').map(a => a.answer), [false])
  step(g, 'rez')
  assert.equal(play(g, a => a.answer === true), 'deferred')
  const balance = g.corp.credits
  assert.equal(g.corp.hand.length, 2)
  play(g, a => a.dynamic === 'pump')
  step(g, 'continue')
  for (const game of [g, reopen(g)]) {
    const intent = game.project('corp').earlyChoice!
    assert.equal(intent.state, 'interrupted')
    assert.equal(intent.interruptedBy, 'rising_tide')
    assert.equal(game.corp.credits, balance)
    play(game, a => a.answer === true)
    assert.equal(game.corp.credits, balance - 2)
    assert.equal(game.project('corp').earlyChoice, undefined)
    step(game, 'select')
    assert.equal(game.corp.hand.length, 0)
    assert.equal(game.run, undefined)
  }
})

test('Approach & pass and explicit stops leave the actual toll unanswered', () => {
  for (const mode of ['smart', 'always', 'able', 'pass']) {
    const g = setup()
    live(g, 'manegarm_skunkworks', 'rd')
    install(g, 'no_free_lunch')
    g.runner.credits = 2
    g.apply('runner', 'stop/approach-server/' + mode)
    approach(g, mode === 'smart')
    if (mode === 'always' || mode === 'able') {
      assert.equal(g.project('runner').window, 'approach-server')
      assert.equal(g.project('runner').earlyChoice, undefined)
      step(g, 'continue')
    }
    const v = g.project('runner')
    assert.equal(v.window, undefined)
    assert.equal(v.focus?.id, 'manegarm_skunkworks')
    assert.ok(v.actions.every(a => a.kind === 'choice'))
  }
})

test('No added stop for an unusable Anoetic Void or a preview across competing public approach triggers', () => {
  const g = setup()
  live(g, 'anoetic_void', 'rd')
  g.corp.credits = 0
  approach(g)
  assert.ok(g.run?.successful)
  const other = setup()
  live(other, 'manegarm_skunkworks', 'rd')
  live(other, 'letheia_nisei', 'rd')
  approach(other)
  assert.ok(!other.project(other.actingSeat).earlyChoice)
  assert.equal(other.run?.flags['approach:rd'], 1)
})

test('A facedown defense and a bluff give the Runner the same Manegarm question and waiting view', () => {
  function turn(hidden: string) {
    const g = setup()
    live(g, 'manegarm_skunkworks', 'rd')
    install(g, hidden, 'rd')
    approach(g)
    const offer = g.project('runner')
    assert.equal(offer.earlyChoice?.id, 'manegarm_skunkworks')
    assert.equal(play(g, a => a.mode === 'pay'), 'deferred')
    return [offer, g.project('runner')]
  }
  assert.deepEqual(turn('anoetic_void'), turn('amaze_amusements'))
})

test('Baker redirects only after the Corp passes and before the destination’s defenses trigger', () => {
  const g = setup()
  install(g, 'mantle')
  install(g, 'baker')
  live(g, 'manegarm_skunkworks', 'rd')
  live(g, 'anoetic_void', 'archives')
  g.apply('corp', 'stop/approach-server/always')
  step(g, 'credit')
  play(g, a => a.id === 'baker')
  step(g, 'continue')
  assert.equal(g.project('runner').earlyChoice?.id, 'baker')
  assert.equal(play(g, a => a.mode === 'rd'), 'deferred')
  assert.equal(g.run!.server, 'archives')
  for (const game of [g, reopen(g)]) {
    step(game, 'continue')
    const v = game.project('runner')
    assert.equal(v.run!.server, 'rd')
    assert.equal(v.earlyChoice, undefined)
    assert.equal(v.window, undefined)
    assert.equal(v.focus!.id, 'manegarm_skunkworks')
  }
})

test('Cayambe preserves the quoted toll when Yagi-Uda replaces advanced ice and asks at the new price', () => {
  const g = setup()
  live(g, 'cayambe_grid', 'rd')
  const ice = install(g, 'palisade', 'rd')
  ice.counters.advancement = 2
  scored(g, 'project_yagi_uda', 1)
  const replacement = add(g, 'palisade')
  approach(g)
  step(g, 'continue')
  const balance = g.runner.credits
  assert.equal(play(g, a => a.answer === true), 'deferred')
  play(g, a => a.id === 'project_yagi_uda')
  play(g, a => a.card === ice.uid)
  play(g, a => a.card === replacement.uid)
  play(g, a => a.answer === false) // Decline Yagi-Uda's jack-out.
  if (g.actingSeat === 'corp') step(g, 'continue')
  const game = reopen(g)
  const old = game.project('runner').earlyChoice!
  assert.equal(old.state, 'interrupted')
  assert.deepEqual(old.answer, { key: 'Pay {0}₡', args: { 0: 2 } })
  play(game, a => a.answer === true && a.label === 'Continue run')
  assert.equal(game.runner.credits, balance)
  assert.ok(game.run?.successful)
})

test('An unaffordable Cayambe toll without a Smart stop ends the run without asking for payment', () => {
  const g = setup()
  live(g, 'cayambe_grid', 'rd')
  install(g, 'palisade', 'rd').counters.advancement = 1
  g.runner.credits = 0
  approach(g)
  step(g, 'continue')
  assert.equal(g.run, undefined)
  assert.ok(!g.flags.success)
  assert.equal(g.runner.credits, 1)
})

test('An older save with a pending movement or card answer restores with the same reply and costs', () => {
  const g = setup()
  live(g, 'manegarm_skunkworks', 'rd')
  g.apply('corp', 'stop/movement/always')
  g.apply('corp', 'stop/approach-server/always')
  approach(g)
  const expectedMove = g.project('runner').movementChoice!
  assert.equal(expectedMove.state, 'queued')
  // Prior positions stored both types of answer on the run.
  g.run!.movementChoice = expectedMove
  delete g.priorityIntent
  const restored = reopen(g)
  assert.deepEqual(restored.project('runner').movementChoice, expectedMove)
  step(restored, 'continue')
  play(restored, a => a.mode === 'pay')
  const expectedAnswer = restored.project('runner').earlyChoice
  const intent = restored.priorityIntent!
  assert.equal(intent.window, 'approach-server')
  const { window, answer, amount, event, key, ...pending } = intent
  restored.run!.earlyChoice = { ...pending, choice: String(pending.choice), toll: amount }
  delete restored.priorityIntent
  const game = reopen(restored)
  assert.deepEqual(game.project('runner').earlyChoice, expectedAnswer)
  const balance = game.runner.credits
  step(game, 'continue')
  assert.ok(game.run?.successful)
  assert.equal(game.runner.credits, balance - 5)
})
