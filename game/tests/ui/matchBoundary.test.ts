import assert from 'node:assert/strict'
import test from 'node:test'
import { msg } from '../../engine/messages.ts'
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

test('Undertow follows the action that granted the winning steal, even without captions or a play window', () => {
  const runner = { deep_dive: 'Undertow' } as const
  const resultAction = { kind: 'play', key: 'p1', uid: 'event1', id: 'deep_dive' } as const
  const win = {
    winner: 'runner', winCondition: 'points', resultAction,
    agendaWin: { source: 'send_a_message', from: 'rd', previous: 6 },
  } as const
  assert.equal(finaleFor(win, { runner }), 'deep_dive')
  assert.equal(finaleFor(win), undefined)
  assert.equal(finaleFor({ ...win, winner: 'corp' }, { runner }), undefined)
  assert.equal(finaleFor({ ...win, winCondition: 'wrongGoal' }, { runner }), undefined)
  const agendaWin = { ...win.agendaWin, deepDive: 2 as const }
  for (const action of [{ ...resultAction, kind: 'ability' as const }, { ...resultAction, id: 'jailbreak' }])
    assert.equal(finaleFor({ ...win, agendaWin, resultAction: action }, { runner }), undefined)
})

test('Earlier Undertow replays use the linked winning steal in that viewer’s log', () => {
  const runner = { deep_dive: 'Undertow' } as const
  const steal = { kind: 'score', raw: 'Steal', message: msg('Steal') } as const
  const cause = { kind: 'card', id: 'deep_dive', uid: 'event1', playAt: 8 } as const
  const win = {
    winner: 'runner' as const, winCondition: 'points' as const,
    agendaWin: { source: 'send_a_message', from: 'rd', previous: 6, at: 12 },
    logCount: 13, logMessages: [{ ...steal, cause }, { kind: 'result' as const, raw: 'Win', message: msg('Win') }],
  }
  assert.equal(finaleFor(win, { runner }), 'deep_dive')
  assert.equal(finaleFor(win), undefined)
  assert.equal(finaleFor(win, { corp: runner }), undefined)
  assert.equal(finaleFor({ ...win, winner: 'corp' }, { runner }), undefined)
  assert.equal(finaleFor({ ...win, winCondition: 'wrongGoal' }, { runner }), undefined)
  // An earlier dive or a stale legacy count cannot override the linked steal.
  const agendaWin = { ...win.agendaWin, at: 13, deepDive: 1 as const }
  for (const other of [undefined, { ...cause, id: 'jailbreak' }, { ...cause, playAt: undefined }]) {
    const logMessages = [{ ...steal, cause }, { ...steal, cause: other }]
    assert.equal(finaleFor({ ...win, agendaWin, logMessages }, { runner }), undefined)
  }
  assert.equal(finaleFor({ ...win, agendaWin, logMessages: [] }, { runner }), undefined)
  // Finishing an old, still-resolving play can link a new steal without
  // an action key. Its event supersedes even a conflicting old caption.
  const event = { kind: 'steal', side: 'runner', id: win.agendaWin.source, points: 2, at: 0, cause } as const
  const linked = { ...win, eventCount: 7, agendaWin: { ...win.agendaWin, event: 7 } }
  assert.equal(finaleFor({ ...linked, events: [event], logMessages: [] }, { runner }), 'deep_dive')
  assert.equal(finaleFor({ ...linked, events: [{ ...event, cause: undefined }] }, { runner }), undefined)
})

test('Older replays with a Deep Dive count keep Undertow on either winning access', () => {
  const runner = { deep_dive: 'Undertow' } as const
  const win = { winner: 'runner', winCondition: 'points' } as const
  const agenda = { source: 'send_a_message', from: 'rd', previous: 6 }
  assert.equal(finaleFor({ ...win, agendaWin: agenda }, { runner }), undefined)
  for (const deepDive of [1, 2] as const) {
    const result = { ...win, agendaWin: { ...agenda, deepDive } }
    assert.equal(finaleFor(result, { runner }), 'deep_dive')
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
