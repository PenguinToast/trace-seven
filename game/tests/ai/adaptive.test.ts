import test from 'node:test'
import assert from 'node:assert/strict'
import { startAdaptive, startOpponentTurn, observePlayer, nextSkill } from '../../ai/adaptive.ts'
import { fixture, add } from '../rulings/corpRulingsHelpers.ts'

test('Only repeated informative turns change the opponent, not a forced play or an unfamiliar line', () => {
  const g = fixture()
  g.runner.hand.length = 0
  add(g, 'sure_gamble')
  g.runner.credits = 4
  const view = {
    ...g.project('runner'), decision: 'runner' as const, phase: 'action', actions: [
      { key: 'a', kind: 'credit', label: '' },
      { key: 'b', kind: 'draw', label: '' },
      { key: 'c', kind: 'run', server: 'archives', label: '' },
      { key: 'd', kind: 'run', server: 'rd', label: '' },
    ],
  }
  // No policy picks empty Archives.
  const unknown = startAdaptive()
  observePlayer(unknown, view, 'c')
  assert.equal(unknown.pending, 0)
  // Only Architect funds Sure Gamble before attacking open R&D.
  const state = startAdaptive()
  view.runner.hand.push({ uid: 'spare', id: 'sure_gamble' })
  for (let i = 0; i < 3; i++) observePlayer(state, view, 'a')
  assert.equal(state.tier, 1)
  startOpponentTurn(state)
  assert.equal(state.tier, 1)
  observePlayer(state, { ...view, turn: view.turn + 1 }, 'a')
  startOpponentTurn(state)
  assert.equal(state.tier, 2)
  const estimate = state.estimate
  observePlayer(state, { ...view, phase: 'choice' }, 'b')
  observePlayer(state, { ...view, actions: [view.actions[1]] }, 'b')
  startOpponentTurn(state)
  assert.equal(state.estimate, estimate)
})

test('When moves give no signal, two normal results can change the starting tier', () => {
  for (const won of [true, false]) {
    let skill = nextSkill(startAdaptive(), won)
    assert.equal(startAdaptive(skill).tier, 1)
    skill = nextSkill(skill, won)
    assert.equal(startAdaptive(skill).tier, won ? 2 : 0)
    for (let n = 0; n < 12; n++) skill = nextSkill(skill, !won)
    assert.equal(startAdaptive(skill).tier, won ? 0 : 2)
  }
})
