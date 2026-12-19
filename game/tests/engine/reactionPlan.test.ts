import assert from 'node:assert/strict'
import test from 'node:test'
import { InvalidPick } from '../../engine/groupPick.ts'
import { bundlePlan } from '../../puzzles/bundle.ts'
import { puzzleOptions } from '../../puzzles/moves.ts'
import { add, agenda, fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('A scoring order pauses at Vera’s reveal and private grip pick without changing turn history', () => {
  const g = fixture(true)
  live(g, 'vera_ivanovna_shuyskaya')
  const scorer = agenda(g, 'offworld_office')
  start(g)
  step(g, 'score', scorer)
  const credits = g.corp.credits
  const orderKeys = g.project('corp').actions.map(a => a.key).reverse()
  const restored = reopen(g)
  for (const game of [g, restored]) {
    game.apply('corp', orderKeys[0], { orderKeys })
    const consent = game.project('corp')
    assert.deepEqual(consent.reaction?.queued, [{ uid: scorer.uid, id: scorer.id }])
    assert.ok(consent.runner.hand.every(c => !c.id))
    game.apply('corp', consent.actions.find(a => a.answer)!.key)
    const pick = game.project('corp')
    assert.ok(pick.actions.every(a => !a.card))
    for (const other of ['runner', 'spectator'] as const) {
      assert.equal(game.project(other).reaction?.queued, undefined)
      assert.deepEqual(game.project(other).actions, [])
    }
    assert.equal(game.corp.credits, credits)
    game.apply('corp', pick.actions[0].key)
    assert.equal(game.corp.credits, credits + 7)
    assert.equal(game.turnOrders, undefined)
  }
  assert.deepEqual(restored.frame(), g.frame())
})

test('An encounter order requires every copy, excludes joint declines and never spends a counter itself', () => {
  const g = fixture(true)
  g.active = 'runner'
  const first = install(g, 'malandragem')
  const alternative = install(g, 'curupira')
  alternative.counters.power = 3
  const last = install(g, 'malandragem')
  live(g, 'palisade', 'rd')
  start(g)
  const view = () => g.project('runner')
  g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  const menu = view()
  assert.deepEqual(menu.reaction?.order?.cards, [first.uid, alternative.uid, last.uid])
  const [a, b, c, skip] = menu.actions.map(o => o.key)
  const portable = puzzleOptions(menu)
  const order = { orderKeys: [portable[2].move, portable[0].move, portable[1].move] }
  assert.deepEqual(bundlePlan(menu, portable[2].action, order, portable), { orderKeys: [c, a, b] })
  for (const orderKeys of [[c, a], [c, a, a], [c, a, skip], [c, a, b, skip]])
    assert.throws(() => g.apply('runner', c, { orderKeys }), InvalidPick)
  assert.deepEqual(view(), menu)
  g.apply('runner', c, { orderKeys: [c, a, b] })
  assert.equal(view().focus?.uid, last.uid)
  assert.deepEqual(view().reaction?.queued?.map(c => c.uid), [first.uid, alternative.uid])
  const stopped = reopen(g)
  stopped.apply('runner', 'cancel-order')
  stopped.apply('runner', stopped.project('runner').actions.find(a => a.mode === 'decline')!.key)
  assert.equal(stopped.project('runner').reaction?.order?.cards.length, 2)
  g.apply('runner', view().actions.find(a => a.mode === 'spend')!.key)
  assert.equal(view().reaction?.queued, undefined)
  assert.deepEqual([first, alternative, last].map(c => c.counters.power), [2, 3, 1])
})

test('Enabling another bypass during the encounter returns the remaining order to the player', () => {
  const g = fixture()
  g.active = 'runner'
  const ice = live(g, 'palisade')
  const cur = install(g, 'curupira'), mal = install(g, 'malandragem'), chisel = install(g, 'chisel')
  cur.counters.power = 3
  start(g)
  const view = () => g.project('runner')
  g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === ice.server)!.key)
  assert.deepEqual(view().reaction?.order?.cards, [cur.uid, chisel.uid])
  const orderKeys = view().actions.map(a => a.key).reverse()
  g.apply('runner', orderKeys[0], { orderKeys })
  assert.deepEqual(view().reaction?.order?.cards, [cur.uid, mal.uid])
  assert.equal(view().reaction?.queued, undefined)
})

test('A trash batch preserves two matches of the same identity and their exact targets across restart', () => {
  const g = fixture(true)
  g.active = 'runner'
  const hiram = identity(g, 'hiram_0mission_svensson_shadow_of_the_past')
  const event = add(g, 'the_price')
  start(g)
  for (const id of ['carnivore', 'sure_gamble', 'airbladex_jsrf_ed', 'strike_fund']) add(g, id, 'deck')
  step(g, 'play', event)
  const [strike, airblade, carnivore] = g.project('runner').actions
  const orderKeys = [strike.key, carnivore.key, airblade.key]
  g.apply('runner', strike.key, { orderKeys })
  const offer = g.project('runner')
  assert.deepEqual(offer.reaction?.queued, ['carnivore', 'airbladex_jsrf_ed'].map(subject =>
    ({ uid: hiram.uid, id: hiram.id, subject })))
  const restored = reopen(g)
  assert.deepEqual(restored.frame(), g.frame())
  for (const game of [g, restored]) {
    game.apply('runner', offer.actions.find(a => a.answer)!.key)
    assert.equal(game.project('runner').log.filter(line => line.startsWith(hiram.card.title)).length, 2)
    assert.equal(game.project('runner').reaction?.queued, undefined)
  }
  assert.deepEqual(restored.frame(), g.frame())
})
