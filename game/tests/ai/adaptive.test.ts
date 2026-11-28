import test from 'node:test'
import assert from 'node:assert/strict'
import { startAdaptive, startOpponentTurn, observePlayer, nextSkill } from '../../ai/adaptive.ts'
import { choose } from '../../ai.ts'
import { fixture, add, start, agenda } from '../rulings/corpRulingsHelpers.ts'

test('Informative turns move at most half a level, forced and unfamiliar plays leave it alone', () => {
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
  const unknown = startAdaptive(undefined, 'runner')
  observePlayer(unknown, view, 'c')
  assert.equal(unknown.pending, 0)
  // Only Architect funds Sure Gamble before attacking open R&D.
  const state = startAdaptive(undefined, 'runner')
  view.runner.hand.push({ uid: 'spare', id: 'sure_gamble' })
  // Easy and Medium favor the open R&D run. It can be a stronger
  // signal to ease up on a more demanding list. Mixed lists fall between.
  function runSignal(swift: number) {
    const player = startAdaptive(undefined, 'runner')
    observePlayer(player, { ...view, decklist: { sure_gamble: 3, swift } }, 'd')
    return player.pending
  }
  assert.equal(runSignal(0), 0)
  assert.ok(runSignal(2) < runSignal(1) && runSignal(1) < runSignal(0))
  for (let i = 0; i < 3; i++) observePlayer(state, view, 'a')
  assert.equal(state.tier, 1)
  startOpponentTurn(state, 'runner')
  assert.equal(state.tier, 1.5)
  for (let turn = 1; turn <= 3; turn++) {
    observePlayer(state, { ...view, turn: view.turn + turn }, 'a')
    startOpponentTurn(state, 'runner')
  }
  assert.equal(state.tier, 2)
  const estimate = state.estimate
  observePlayer(state, { ...view, phase: 'choice' }, 'b')
  observePlayer(state, { ...view, actions: [view.actions[1]] }, 'b')
  startOpponentTurn(state, 'runner')
  assert.equal(state.estimate, estimate)
})

test('Results alone can reach Intro for a Runner and a single win after a streak does not undo it', () => {
  for (const side of ['runner', 'corp'] as const) {
    let skill = nextSkill(startAdaptive(undefined, side), false, side)
    assert.equal(startAdaptive(skill, side).tier, 0.5)
    for (let n = 0; n < 12; n++) skill = nextSkill(skill, false, side)
    const floor = side === 'runner' ? -1 : 0
    assert.equal(startAdaptive(skill, side).tier, floor)
    skill = nextSkill(skill, true, side)
    assert.equal(startAdaptive(skill, side).tier, floor)
    for (let n = 0; n < 12; n++) skill = nextSkill(skill, true, side)
    assert.equal(startAdaptive(skill, side).tier, 2)
  }
})

test('Intro protects a scoring remote cheaply, Intro+ guards HQ, and both still take a score', () => {
  const g = fixture()
  g.corp.hand.length = 0
  add(g, 'offworld_office')
  const cheap = add(g, 'anemone')
  const big = add(g, 'pharos', 'deck')
  start(g)
  const v = g.project('corp')
  const installs = [-1, -0.5, 0].map(tier => {
    const key = choose(v, tier, {})
    const action = v.actions.find(a => a.key === key)!
    return [action.card, action.server]
  })
  assert.deepEqual(installs, [[cheap.uid, 'new'], [big.uid, 'hq'], [big.uid, 'rd']])

  const score = fixture()
  agenda(score, 'offworld_office')
  start(score)
  const ready = score.project('corp')
  for (let tier = -1; tier <= 2; tier += 0.5) {
    const key = choose(ready, tier, {})
    assert.equal(ready.actions.find(a => a.key === key)?.kind, 'score')
  }
})
