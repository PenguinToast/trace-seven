import assert from 'node:assert/strict'
import test from 'node:test'
import { orderAs, registry, type Definition } from '../../engine/api.ts'
import { inferQuestion } from '../../engine/publicQuestion.ts'
import type { Match } from '../../engine.ts'
import { msg } from '../../engine/messages.ts'
import type { Side } from '../../types.ts'
import { fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function lastClick(side: Side) {
  const g = fixture(true)
  g.active = side
  start(g)
  while (g[side].hand.length > g.handSize(side)) g.move(g[side].hand.at(-1)!, 'deck')
  g[side].clicks = 1
  return g
}

function end(g: Match) {
  step(g, 'credit')
  step(g, 'end-turn')
}

function answer(g: Match, value: string | boolean) {
  const v = g.project(g.actingSeat)
  const o = v.actions.find(a => a.kind === 'choice' && (a.mode === value || a.answer === value))
  assert.ok(o)
  return g.apply(v.side, o.key)
}

test('Clearinghouse keeps its quoted damage private until the Runner passes and can be declined after an interruption', () => {
  const g = lastClick('runner')
  const house = live(g, 'clearinghouse')
  house.counters.advancement = 1
  const hype = live(g, 'hype_machine', house.server)
  install(g, 'no_free_lunch')
  g.apply('runner', 'stop/start-window/always')
  end(g)
  assert.equal(g.project('corp').window, 'start-window')
  assert.equal(g.project('corp').earlyChoice?.id, house.id)
  step(g, 'ability', hype)
  assert.equal(house.counters.advancement, 2)
  const decline = reopen(g)
  assert.equal(answer(g, true), 'deferred')
  answer(decline, false)
  for (const seat of ['runner', 'omni', 'spectator'] as const) {
    assert.equal(g.project(seat).earlyChoice, undefined)
    assert.deepEqual(g.project(seat), decline.project(seat))
  }
  const committed = reopen(g)
  const cards = committed.runner.hand.length
  step(committed, 'continue')
  assert.equal(committed.runner.hand.length, cards - 2)
  assert.ok(committed.corp.discard.some(p => p.uid === house.uid))

  step(g, 'ability')
  const interrupted = g.project('corp').earlyChoice
  assert.equal(interrupted?.state, 'interrupted')
  assert.deepEqual(interrupted.answer, msg('Trash to do {0} meat damage', 2))
  if (g.actingSeat === 'runner') step(g, 'continue')
  answer(g, false)
  assert.equal(g.runner.hand.length, cards)
  assert.equal(house.zone, 'installed')
})

test('Bankhar permits a boost before the recurring credit refills and marks the chosen server only after the Corp passes', () => {
  const g = lastClick('corp')
  const bankhar = install(g, 'tsakhia_bankhar_gantulga')
  const tide = install(g, 'rising_tide')
  const mantle = install(g, 'mantle')
  g.apply('corp', 'stop/start-window/always')
  end(g)
  assert.equal(g.project('runner').window, 'start-window')
  step(g, 'ability', tide)
  assert.equal(mantle.counters.credit, 0)
  answer(g, 'rd')
  assert.equal(bankhar.marks['bankhar:rd'], undefined)
  step(g, 'continue')
  assert.equal(mantle.counters.credit, 1)
  assert.equal(bankhar.marks['bankhar:rd'], g.serial)
})

test('A boost that could enable Supercorridor adds no stop of its own', () => {
  const g = lastClick('runner')
  install(g, 'supercorridor')
  install(g, 'rising_tide')
  g.runner.credits = g.corp.credits
  end(g) // The final click put the Runner one credit ahead.
  assert.equal(g.active, 'corp')
  assert.equal(g.runner.credits, g.corp.credits + 1)
})

test('At an existing end-window stop a paid boost can bring Supercorridor into range', () => {
  const g = lastClick('runner')
  install(g, 'supercorridor')
  install(g, 'no_free_lunch')
  const tide = install(g, 'rising_tide')
  g.runner.tags = 1
  g.runner.credits = g.corp.credits
  end(g)
  const v = g.project('runner')
  assert.equal(v.window, 'end-window')
  assert.equal(v.earlyChoice?.id, 'supercorridor')
  assert.equal(v.actions.some(a => a.answer === true), false)
  step(g, 'ability', tide)
  assert.equal(g.runner.credits, g.corp.credits)
  answer(g, true)
  assert.equal(g.runner.credits, v.corp.credits + 2)
})

test('A rez breaks the credit tie, cancels Supercorridor and lets the Runner match the new amount', () => {
  const g = lastClick('runner')
  install(g, 'supercorridor')
  const tide = install(g, 'rising_tide')
  const nico = install(g, 'nico_campaign', 'new')
  g.runner.credits = g.corp.credits - 1
  g.apply('corp', 'stop/end-window/always')
  end(g)
  answer(g, true)
  step(g, 'rez', nico)
  step(g, 'continue')
  assert.equal(g.project('runner').earlyChoice?.state, 'interrupted')
  assert.ok(!g.project('runner').actions.some(a => a.answer === true))
  const paid = g.corp.credits
  step(g, 'ability', tide)
  const restored = reopen(g)
  step(restored, 'ability', tide)
  answer(restored, true)
  step(restored, 'continue')
  assert.equal(restored.runner.credits, paid + 2)
})

test('Underdome allows a final paid play and only calculates discards after the chosen reward', () => {
  const g = lastClick('runner')
  live(g, 'palisade', 'rd')
  install(g, 'underdome_irregulars')
  const tide = install(g, 'rising_tide')
  g.runner.tags = 1
  step(g, 'credit')
  const before = g.project('runner')
  assert.equal(before.earlyChoice?.id, 'underdome_irregulars')
  assert.equal(before.runner.clicks, 0)
  assert.ok(!before.actions.some(a => a.discardCount))
  step(g, 'ability', tide)
  assert.equal(g.runner.credits, before.runner.credits - 1)

  const later = reopen(g)
  step(later, 'end-turn')
  assert.equal(later.project('runner').earlyChoice, undefined)
  assert.equal(later.project('runner').focus?.id, 'underdome_irregulars')
  step(later, 'choice')
  step(g, 'choice')
  assert.equal(g.runner.hand.length, 7)
  assert.equal(g.project('runner').actions[0].discardCount, 2)
  assert.deepEqual(g.project('runner').runner.hand, later.project('runner').runner.hand)
})

test('Underdome adds no question if no ice was rezzed, or if both copies must resolve', () => {
  for (const rezzed of [false, true]) {
    const g = lastClick('runner')
    const card = install(g, 'underdome_irregulars')
    if (rezzed) {
      live(g, 'palisade', 'rd')
      install(g, 'underdome_irregulars')
    }
    step(g, 'credit')
    assert.equal(g.project('runner').earlyChoice, undefined)
    step(g, 'end-turn')
    if (!rezzed) assert.equal(card.zone, 'discard')
  }
})

test('Grid destinations take effect at turn end and preserve Isaac Liberdade’s advancement choice', () => {
  for (const id of ['vovo_ozetti', 'adrian_seis', 'isaac_liberdade']) {
    const g = lastClick('corp')
    const grid = live(g, id, 'hq')
    const ice = install(g, 'palisade', 'rd')
    g.apply('runner', 'stop/end-window/always')
    end(g)
    assert.equal(g.project('corp').earlyChoice?.id, id)
    assert.equal(answer(g, 'rd'), 'deferred')
    assert.equal(grid.server, 'hq')
    step(g, 'continue')
    assert.equal(grid.server, 'rd')
    if (id === 'isaac_liberdade') {
      assert.equal(g.project('corp').earlyChoice, undefined)
      step(g, 'select', ice)
      assert.equal(ice.counters.advancement, 1)
    }
  }
})

test('The Holo Man inherits the move question at turn start, with no change to its definition', () => {
  const g = lastClick('runner')
  const grid = live(g, 'the_holo_man', 'hq')
  g.apply('runner', 'stop/start-window/always')
  end(g)
  assert.equal(g.project('corp').window, 'start-window')
  assert.equal(g.project('corp').earlyChoice?.id, grid.id)
  assert.equal(answer(g, 'rd'), 'deferred')
  assert.equal(g.project('runner').earlyChoice, undefined)
  assert.equal(grid.server, 'hq')
  step(g, 'continue')
  assert.equal(grid.server, 'rd')
})

test('The Holo Man does not get to move ahead of another turn-start trigger', () => {
  const g = lastClick('runner')
  live(g, 'the_holo_man', 'hq')
  live(g, 'clearinghouse')
  g.apply('runner', 'stop/start-window/always')
  end(g)
  assert.equal(g.project('runner').window, 'start-window')
  assert.equal(g.project('corp').earlyChoice, undefined)
})

test('Question inference skips unknown conditions, wrappers and competing questions without probing them', () => {
  const turnStart = registry.clearinghouse.on!.turnStart
  const hidden = () => assert.fail('A private condition ran during registration')
  const candidates: Definition[] = [
    { on: { turnStart }, when: { turnStart: hidden } },
    { on: { turnStart: orderAs(hidden, turnStart) } },
    { on: { turnStart, turnEnd: registry.supercorridor.on!.turnEnd } },
  ]
  for (const d of candidates) assert.equal(inferQuestion(d).earlyChoice, undefined)
})
