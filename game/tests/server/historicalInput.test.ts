import assert from 'node:assert/strict'
import test from 'node:test'
import { historicalInput } from '../../server/historicalInput.ts'
import { add, fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

test('A migrated Sprint moves the first selection into R&D at the original decision boundary', () => {
  function setup() {
    const game = fixture()
    const sprint = add(game, 'sprint')
    const chosen = add(game, 'bellona')
    start(game)
    return { game, sprint, chosen }
  }
  const current = setup(), old = setup()
  const play = current.game.project('corp').actions.find(a => a.kind === 'play' && a.card === current.sprint.uid)!
  const input = current.game.record('corp', play.key)
  const frame = current.game.frame()
  assert.equal(historicalInput('last-address/2-9684444a0bd060b6', input, frame), input)
  frame.corp.prompt = 'Shuffle a card from HQ into R&D?'
  assert.equal(historicalInput('another build', input, frame), input)
  old.game.resume('corp', historicalInput('last-address/2-9684444a0bd060b6', input, frame))
  step(current.game, 'select', current.chosen)
  step(old.game, 'select', old.chosen)
  assert.equal(current.chosen.zone, 'hand')
  assert.equal(old.chosen.zone, 'deck')
  assert.equal(old.game.replayRule, undefined)
})

test('A migrated Archives ordering finishes its breach and the next run uses current access rules', () => {
  function runArchives() {
    const game = fixture()
    game.active = 'runner'
    add(game, 'urtica_cipher', 'discard')
    add(game, 'hedge_fund', 'discard')
    start(game)
    const run = game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!
    game.record('runner', run.key)
    return game
  }
  const current = runArchives(), old = runArchives()
  const proceed = current.project('runner').actions.find(a => a.kind === 'continue')!
  const input = current.record('runner', proceed.key)
  assert.equal(current.project('runner').phase, 'action')
  // The original transition ended inside the breach, before action timing.
  const route = input.route.filter(([site]) => site.endsWith('/approach-server'))
  old.resume('runner', { ...input, legacyRule: 'archives-order', route })
  const frame = old.frame()
  frame.runner.prompt = 'Choose the next card to access'
  assert.equal(historicalInput('last-address/2-1505c86197bdf94d', input, frame).legacyRule, 'archives-order')
  assert.equal(historicalInput('another build', input, frame), input)
  const order = frame.runner.actions
  assert.equal(order.length, 2)
  assert.ok(order.every(a => a.pickPurpose === 'access'))
  old.record('runner', order[0].key)
  assert.equal(old.project('runner').phase, 'action')
  const again = old.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!
  old.record('runner', again.key)
  step(old, 'continue')
  assert.equal(old.project('runner').phase, 'action')
  assert.equal(old.flags['breach:archives'], 2)
})

test('A historical barrier encounter reaches Malandragem without an extra unfunded Curupira decision', () => {
  function approach() {
    const game = fixture()
    game.active = 'runner'
    const ice = install(game, 'palisade', 'hq')
    install(game, 'curupira').counters.power = 2
    install(game, 'malandragem')
    start(game)
    const run = game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
    game.record('runner', run.key)
    const rez = game.project('corp').actions.find(a => a.kind === 'rez' && a.card === ice.uid)!
    return { game, rez }
  }
  const current = approach()
  const move = current.game.record('corp', current.rez.key)
  assert.ok(move.route.some(([site]) => site === 'order'))
  const frame = current.game.frame()
  assert.equal(frame.runner.focus?.id, 'malandragem')
  const original = { ...move, route: move.route.filter(([site]) => site !== 'order') }
  assert.equal(historicalInput('another build', original, frame), original)
  const old = approach().game
  old.resume('corp', historicalInput('last-address/2-d4f2f0f9eaae5eb2', original, frame))
  assert.deepEqual(old.menu(), current.game.menu())
  assert.equal(old.frame().runner.focus?.id, 'malandragem')
  assert.equal(old.replayRule, undefined)
})
