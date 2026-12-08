import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, install, live, pick, run } from '../rulings/corpRulingsHelpers.ts'

const viewers = ['corp', 'runner', 'spectator'] as const

test('Buffer Drive distinguishes the trigger from a later paid recovery and only logs accepted placements', () => {
  for (const accept of [true, false]) {
    const g = fixture(true)
    g.active = 'runner'
    install(g, 'buffer_drive')
    const badge = install(g, 'solidarity_badge')
    const card = add(g, 'cleaver')
    exercise(g.trash(card), d => pick(d, accept ? card : 'Leave in heap'))
    if (!accept) {
      assert.equal(card.zone, 'discard')
      badge.counters.power = 1
      exercise(g.window('start-window'), d => pick(d, /Remove Buffer Drive/, /Cleaver/, /^Continue|^Pass/))
    }
    assert.equal(g.runner.deck.at(accept ? -1 : 0), card)
    for (const viewer of viewers) {
      assert.deepEqual(g.project(viewer).log.filter(line => line.startsWith('Runner puts')), [
        accept ? 'Runner puts Cleaver on the bottom of the stack · Buffer Drive'
          : 'Runner puts Cleaver on top of the stack · Buffer Drive',
      ])
    }
  }
})

test('The Class Act announces the placement before the draw without revealing the chosen card', () => {
  const g = fixture(true)
  g.active = 'runner'
  g.serial = 2
  g.flags = {}
  install(g, 'the_class_act')
  const card = add(g, 'cleaver', 'deck')
  exercise(g.draw('runner', 1), d => pick(d, card))
  assert.equal(g.runner.deck.at(-1), card)
  for (const viewer of viewers) {
    assert.deepEqual(g.project(viewer).log.slice(-2), [
      'Runner puts a card on the bottom of the stack · The Class Act',
      'runner draws 1 card',
    ])
  }
})

test('Lethe only names a faceup card when moving it out of Archives', () => {
  for (const faceup of [false, true]) {
    const g = fixture(true)
    const ice = live(g, 'lethe', 'rd')
    run(g).ice = ice
    const card = add(g, 'palisade', 'discard')
    card.faceup = faceup
    exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, card, 'Top'))
    assert.equal(g.corp.deck[0], card)
    for (const viewer of viewers) {
      assert.equal(g.project(viewer).log.at(-1), faceup
        ? 'Corp puts Palisade on top of R&D · Lethe'
        : 'Corp puts a card on top of R&D · Lethe')
    }
  }
})
