import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { decisionLabel, priorityStep } from '../../decisionLabels.ts'
import { put, rez } from '../rulings/rigCases.ts'

function game() {
  const m = new Match('phases', decks['starter-corp'], decks['starter-runner'])
  const view = () => m.project('omni')
  function choose(kind: string, server?: string) {
    const v = view()
    const a = v.actions.find(a => a.kind === kind && (!server || a.server === server))
    assert.ok(a, v.phase + ' missing ' + kind)
    const label = decisionLabel(v, a)
    m.apply(v.decision, a.key)
    return label
  }
  return { m, view, choose }
}

test('Start turn offers the other player a response before the free draw and spends no click', () => {
  const { m, choose, view } = game()
  m.apply('corp', 'stop/start-window/always')
  m.apply('runner', 'stop/start-window/always')
  choose('keep')
  choose('keep')
  assert.equal(choose('continue'), 'Start turn')
  assert.equal(view().decision, 'runner')
  assert.equal(m.corp.hand.length, 5)
  assert.equal(choose('continue'), 'Let Corp start')
  assert.equal(m.corp.hand.length, 6)
  assert.equal(m.corp.clicks, 3)
  // Smart offers both paid and click actions here. This is no longer a pass.
  assert.equal(view().window, 'response')
  assert.equal(priorityStep(view()), undefined)
})

test('Only a live encounter warns about firing. Passing during movement still allows jacking out', () => {
  const { m, choose, view } = game()
  rez(m, 'palisade', 'hq')
  put(m, 'cleaver')
  m.apply('runner', 'stop/encounter-ice/always')
  m.apply('runner', 'stop/movement/always')
  choose('keep')
  choose('keep')
  for (let i = 0; i < 3; i++) choose('credit')
  choose('end-turn')
  choose(view().actions[0].kind) // Discard down to five.
  choose('run', 'hq')
  const v = view()
  assert.equal(priorityStep(v)?.fires, true)
  assert.ok(v.run)
  // A redirected run can still be in the old window with the old ice on the board.
  const displaced = { ...v, run: { ...v.run, phase: 'movement' } }
  assert.ok(!priorityStep(displaced)?.fires)
  choose('dynamic-ability')
  assert.ok(!priorityStep(view())?.fires)
  assert.equal(choose('continue'), 'Continue past ice')
  assert.equal(view().window, 'movement')
  choose('continue')
  assert.equal(priorityStep(view()), undefined)
  choose('jack-out')
  assert.ok(!view().run)
})
