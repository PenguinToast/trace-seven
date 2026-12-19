import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Action } from '../../types.ts'
import { add, fixture, identity, install, start, step } from '../rulings/corpRulingsHelpers.ts'

function choose(g: Match, matches: (a: Action) => boolean) {
  const action = g.project('corp').actions.find(matches)
  assert.ok(action)
  return g.apply('corp', action.key)
}

test('Focus Group remembers the chosen amount while waiting for an advancement target', () => {
  function pending(amount: number) {
    const g = fixture()
    const operation = add(g, 'focus_group')
    const target = install(g, 'cleaver')
    install(g, 'palisade', 'hq')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    start(g)
    g.flags.lastSuccess = 1
    step(g, 'credit') // Refresh the action menu with Focus Group playable.
    step(g, 'play', operation)
    choose(g, a => a.label.toLowerCase() === 'event')
    choose(g, a => a.mode === amount)
    return { g, target }
  }

  const one = pending(1), two = pending(2)
  assert.deepEqual(one.g.menu(), two.g.menu())
  for (const { g, target } of [one, two]) choose(g, a => a.card === target.uid)
  assert.equal(one.target.counters.advancement, 1)
  assert.equal(two.target.counters.advancement, 2)
  assert.equal(one.g.corp.credits, two.g.corp.credits + 1)
})

test('Predictive Planogram remembers its second effect during The Zwicky Group’s optional draw', () => {
  function pending(mode: 'gain' | 'gain-draw') {
    const g = fixture()
    identity(g, 'the_zwicky_group_invisible_hands')
    const operation = add(g, 'predictive_planogram')
    g.runner.tags = 1
    start(g)
    step(g, 'play', operation)
    choose(g, a => a.mode === mode)
    return g
  }

  const gain = pending('gain'), both = pending('gain-draw')
  assert.deepEqual(gain.menu(), both.menu())
  const before = gain.corp.hand.length
  for (const game of [gain, both]) choose(game, a => a.pickPurpose === 'draw' && a.answer === false)
  assert.equal(gain.corp.hand.length, before)
  assert.equal(both.corp.hand.length, before + 3)
})
