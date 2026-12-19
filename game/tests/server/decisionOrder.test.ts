import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match as Game } from '../../engine.ts'
import { windowAbilities } from '../../engine/actions.ts'
import { registry, type Decision } from '../../engine/api.ts'
import { answerQuestion } from '../../engine/effects.ts'
import { changedBeforeAction, discardContext, passedInstallBeforeTurn, responseKey } from '../../engine/priority.ts'
import { archiveStep, expandArchive, readStored } from '../../server/boardStorage.ts'
import type { Match } from '../../server/model.ts'
import { deal, restoreOffer, restorePosition } from '../../server/recording.ts'
import type { Side } from '../../types.ts'
import { add, install, live, run } from '../rulings/corpRulingsHelpers.ts'

const table: Match = {
  id: 'order', title: 'Active cards', seed: 'review', version: 'test', at: 0,
  head: 0, revision: 0, branch: 0, shares: [], votes: [], memory: {},
  seats: {
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  },
}

test('Deck count key order cannot change a seeded deal, a mulligan or a resumed draw', () => {
  const reordered = structuredClone(table)
  for (const seat of Object.values(reordered.seats)) {
    const deck = seat.deck!
    deck.cards = Object.fromEntries(Object.entries(deck.cards).reverse())
  }
  const original = deal(table)
  const { bytes } = archiveStep({ frame: original.frame(false), menu: original.menu() },
    { kind: 'opening' }, 0, undefined, original)
  const restored = restorePosition(expandArchive(readStored(bytes), 0), reordered)
  const games = [original, deal(reordered), restored]
  function piles(game: Game) {
    return [game.corp, game.runner].map(p =>
      [p.deck, p.hand].map(zone => zone.map(card => [card.id, card.uid])))
  }
  for (const game of games.slice(1)) {
    assert.equal(game.dealFingerprint(), original.dealFingerprint())
    assert.deepEqual(piles(game), piles(original))
  }
  for (const kind of ['mulligan', 'mulligan', 'draw']) {
    const side = original.actingSeat
    const action = original.project(side).actions.find(a => a.kind === kind)!
    for (const game of games) game.apply(side, action.key)
    for (const game of games.slice(1)) assert.deepEqual(piles(game), piles(original))
  }
})

function reverseActiveCards(t: test.TestContext) {
  const original = Game.prototype.activeCards
  t.mock.method(Game.prototype, 'activeCards', function (this: Game, side?: Side) {
    return original.call(this, side).reverse()
  })
}

test('reordering active sources preserves the prior install pass until a public fact changes', t => {
  const game = deal(table)
  const code = install(game, 'self_modifying_code')
  live(game, 'nico_campaign')
  game.active = 'corp'
  const options = windowAbilities(game, 'runner', 'start-window')
  const pass = { key: responseKey(game, 'runner', options), context: discardContext(game, true) }
  const context = discardContext(game)
  assert.ok(passedInstallBeforeTurn(game, pass, options))
  reverseActiveCards(t)
  assert.ok(passedInstallBeforeTurn(game, pass, options))
  assert.equal(changedBeforeAction(game, context, options), false)
  code.counters.power = 1
  assert.equal(passedInstallBeforeTurn(game, pass, options), false)
  assert.ok(changedBeforeAction(game, context, options))
})

test('a saved damage prevention choice retains its actual sources without rechecking conditions', t => {
  const game = deal(table)
  // The current pool has only one unique prevention card per side.
  // A second installation models two independently eligible abilities.
  const shield = install(game, 'airbladex_jsrf_ed')
  const copy = add(game, shield.id)
  game.runner.hand.shift()
  Object.assign(copy, { zone: 'installed', installed: game.serial, faceup: true, counters: { power: 2 } })
  game.rig.push(copy)
  game.active = 'runner'
  run(game)
  const first = game.damage(1, 'net').next()
  assert.ok(!first.done)
  Reflect.set(game, 'current', first.value)
  game.transcript.endStep()
  assert.equal(game.decisionState().choice.choose, 'prevent-damage')
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() }, { kind: 'opening' }, 0, undefined, game)
  const base = expandArchive(readStored(bytes), 0)
  reverseActiveCards(t)
  const when = registry.airbladex_jsrf_ed.when!
  const original = when.beforeDamage
  t.after(() => { when.beforeDamage = original })
  when.beforeDamage = () => assert.fail('rematched an offered prevention')
  const invalid = structuredClone(base)
  const offered = invalid.state.engine!.resolution.selection!.offered
  offered[1] = offered[0]
  assert.throws(() => restorePosition(invalid, table), /offered damage prevention/)
  const restored = restorePosition(base, table)
  assert.deepEqual(restored.menu(), game.menu())
  const decision: Decision = Reflect.get(restored, 'current')
  assert.deepEqual(decision.options.map(o => o.card), [shield.uid, copy.uid])
  const next = answerQuestion(decision, 1)
  assert.ok(!next.done)
  assert.ok(answerQuestion(next.value, 1).done)
  assert.deepEqual(restored.rig.map(p => p.counters.power), [3, 1])
  assert.equal(restored.runner.hand.length, game.runner.hand.length)
})

test('Knowing a fixed deal and its recorded state is insufficient to sign a new live choice', () => {
  const secret = 'server-only-control-key'
  const game = deal(table, undefined, undefined, secret)
  const { bytes } = archiveStep({ frame: game.frame(false), menu: game.menu() },
    { kind: 'opening' }, 0, undefined, game)
  const stored = readStored(bytes)
  const base = expandArchive(stored, 0)
  assert(!JSON.stringify(base.state).includes(secret))
  assert(!JSON.stringify(game.frame(false)).includes(secret))
  const simulation = restorePosition(base, table)
  const recovered = restoreOffer(base, table, stored, secret)
  const key = game.project('corp').actions.find(a => a.kind === 'keep')!.key
  assert(recovered.project('corp').actions.some(a => a.key === key))
  assert.throws(() => recovered.apply('corp', simulation.wireKey(0)), /stale/)
  recovered.apply('corp', key)
  assert.equal(recovered.actingSeat, 'runner')
})
