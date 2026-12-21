import assert from 'node:assert/strict'
import test from 'node:test'
import type { Match } from '../../engine.ts'
import type { Action } from '../../types.ts'
import { add, fixture, identity, install, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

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

test('Psi operations can reopen at either bid without revealing the first or paying twice', () => {
  for (const id of ['cerebral_cast', 'voter_intimidation']) {
    const g = fixture(true)
    const op = add(g, id)
    const target = install(g, 'kati_jones')
    install(g, 'daily_casts')
    g.addToScore(add(g, 'hostile_takeover'), 'runner')
    start(g)
    g.flags.lastSuccess = 1
    step(g, 'credit')
    step(g, 'play', op)
    const corp = g.corp.credits, runner = g.runner.credits
    assert.equal(g.project('corp').psiBid?.id, op.id)
    const match = reopen(g)
    choose(match, o => o.mode === 1)
    choose(g, o => o.mode === 2)
    const differ = reopen(g)
    for (const viewer of ['runner', 'spectator'] as const)
      assert.deepEqual(differ.project(viewer), match.project(viewer))
    for (const game of [match, g, differ]) {
      const matched = game === match
      assert.equal(game.corp.credits, corp)
      game.apply('runner', game.project('runner').actions.find(o => o.mode === 1)!.key)
      if (!matched) {
        assert.equal(game.decisionState().choice.card, id)
        if (id === 'cerebral_cast')
          game.apply('runner', game.project('runner').actions.find(o => o.label === 'Take 1 tag')!.key)
        else choose(game, o => o.card === target.uid)
      }
      assert.equal(game.corp.credits, corp - (matched ? 1 : 2))
      assert.equal(game.runner.credits, runner - 1)
      assert.equal(game.runner.tags, !matched && id === 'cerebral_cast' ? 1 : 0)
      assert.equal(game.runner.discard.some(p => p.uid === target.uid), !matched && id === 'voter_intimidation')
      assert.ok(game.corp.discard.some(p => p.uid === op.uid))
    }
    assert.deepEqual(differ.frame(), g.frame())
  }
})
