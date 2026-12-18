import assert from 'node:assert/strict'
import test from 'node:test'
import { planHeist, nextHeist, starterSignature } from '../../heist/model.ts'
import { campaignId } from '../../protocol.ts'
import { boundaryStyle, finaleFor, resultUsesPoints } from '../../ui/table/boundaryPolicy.ts'

test('A public finale requires the actual outcome and the side entitled to that win', () => {
  for (const winCondition of ['superdeep_borehole', 'jeitinho', 'flatline', 'exhaustion'] as const) {
    const winner = winCondition === 'jeitinho' || winCondition === 'exhaustion' ? 'runner' : 'corp'
    assert.equal(finaleFor({ winner, winCondition }), winCondition)
    assert.equal(finaleFor({ winner: winner === 'corp' ? 'runner' : 'corp', winCondition }), undefined)
    assert.equal(finaleFor({ winCondition }), undefined)
  }
  const recording = { winner: 'corp' as const, reason: 'Flatline' }
  assert.equal(finaleFor(recording), undefined)
  for (const winCondition of ['points', 'concession', 'wrongGoal'] as const)
    assert.equal(finaleFor({ ...recording, winCondition }), undefined)
})

test('An equipped winning dive can end on either access, but a normal steal keeps the points result', () => {
  const runner = { deep_dive: 'Undertow' } as const
  const win = { winner: 'runner', winCondition: 'points' } as const
  const agenda = { source: 'send_a_message', from: 'rd', previous: 6 }
  assert.equal(finaleFor({ ...win, agendaWin: agenda }, { runner }), undefined)
  for (const deepDive of [1, 2] as const) {
    const result = { ...win, agendaWin: { ...agenda, deepDive } }
    assert.equal(finaleFor(result, { runner }), 'deep_dive')
    assert.equal(finaleFor(result), undefined)
    assert.equal(finaleFor(result, { corp: runner }), undefined)
    assert.equal(finaleFor({ ...result, winCondition: 'wrongGoal' }, { runner }), undefined)
  }
})

test('A mission uses the point totals when they count toward the objective or decide the game', () => {
  for (const mission of ['receipt', 'terms', 'line', 'vault', 'clinic', 'photo', 'fraud', 'envelopes', 'ballots'] as const) {
    assert.equal(resultUsesPoints({ mission }, 'missionComplete'), false)
    assert.equal(resultUsesPoints({ mission }, 'points'), true)
  }
  for (const mission of ['theft', 'license', 'renew', 'seal'] as const) {
    assert.equal(resultUsesPoints({ mission }, 'missionComplete'), true)
  }
  assert.equal(resultUsesPoints({ mission: 'seal' }, 'missionDeadline'), true)
  assert.equal(resultUsesPoints({ lesson: 'corpFlatline' }, 'flatline'), false)
  assert.equal(resultUsesPoints({ lesson: 'corpGame' }, 'flatline'), true)
  assert.equal(resultUsesPoints({ mission: 'ballots', fullGame: true }, 'concession'), true)
  assert.equal(resultUsesPoints({ room: 'private' }, 'concession'), true)
})

test('A lost raid can continue the heist, but a flatline or concession goes directly to the finale', () => {
  const first = planHeist(starterSignature, 1, 1, 'warehouse')
  const second = nextHeist(first)
  const third = nextHeist(second)
  const finale = nextHeist(third)
  for (const heist of [first, second, third]) {
    assert.equal(boundaryStyle({ heist }, 'opening'), 'handshake')
    assert.equal(boundaryStyle({ heist, winner: 'runner', reason: 'Job complete' }, 'result'), 'handshake')
    assert.equal(boundaryStyle({ heist, winner: 'corp', reason: 'Agenda points' }, 'result'), 'handshake')
    for (const reason of ['Flatline', 'Concession']) {
      assert.equal(boundaryStyle({ heist, winner: 'corp', reason }, 'result'), 'crosscut')
    }
  }
  assert.equal(finale.job, 'hq')
  assert.equal(boundaryStyle({ heist: finale }, 'opening'), 'crosscut')
  assert.equal(boundaryStyle({ heist: finale, winner: 'runner', reason: 'Agenda points' }, 'result'), 'crosscut')
})

test('Full-game campaign chapters still use story results. Lessons and puzzles keep their own flow', () => {
  const chapter = { chapter: 4, campaign: campaignId }
  for (const moment of ['opening', 'result'] as const) {
    assert.equal(boundaryStyle(chapter, moment), 'crosscut')
    assert.equal(boundaryStyle({ ...chapter, runId: 'lessons' }, moment), undefined)
    assert.equal(boundaryStyle({ puzzle: 'run' }, moment), undefined)
  }
  assert.equal(boundaryStyle({}, 'opening'), 'crosscut')
  assert.equal(boundaryStyle({}, 'result'), 'handshake')
  // A legacy story has no matching artwork and must never show the safehouse.
  assert.equal(boundaryStyle({ chapter: 4, campaign: 'retired' }, 'result'), 'handshake')
})
