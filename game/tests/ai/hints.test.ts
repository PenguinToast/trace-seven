import assert from 'node:assert/strict'
import test from 'node:test'
import { recommend } from '../../ai.ts'
import type { Action, Player, Side, View } from '../../types.ts'

function player(id: string): Player {
  return {
    identity: { uid: id, id }, hand: [], discard: [], scored: [], other: [],
    deck: 8, credits: 30, points: 0, goal: 6, clicks: 4, handSize: 5,
  }
}

// The hint worker has only one seat's board. Its result must refer to
// the exact offered action even when all translated captions are equal.
function position(side: Side, actions: Action[]): View {
  return {
    side, decision: side, active: 'runner', turn: 2, phase: 'choice', actions, log: [],
    corp: player('jinteki_restoring_humanity'), runner: player('the_catalyst_convention_breaker'),
    rig: [], servers: ['hq', 'rd', 'archives', 'remote1'].map(id => ({ id, label: id, ice: [], root: [] })),
  }
}

test('A cache hint uses the earned ice report and leaves time to recover', () => {
  const v = position('runner', ['push', 'extract'].map(mode => ({ kind: 'choice', key: mode, mode, label: '' })))
  const [push, extract] = v.actions
  v.servers[3].ice.push({ uid: 'ice' })
  v.servers[3].root.push({ uid: 'root' })
  v.rig.push({ uid: 'breaker', id: 'unity' })
  v.runner.hand = [0, 1, 2].map(n => ({ uid: 'card' + n, id: 'sure_gamble' }))
  v.heist = { job: 'lab', progress: 2, targets: [], pushing: false, bonus: false, intel: [] }
  assert.equal(recommend(v)?.action, extract)
  v.heist.ice = 'barrier'
  assert.equal(recommend(v)?.action, extract)
  v.heist.ice = 'code gate'
  assert.equal(recommend(v)?.action, push)
  v.turn = 4
  assert.equal(recommend(v)?.action, extract)
})

test('A hint saves Lightning Laboratory when no ice needs rezzing', () => {
  const id = 'lightning_laboratory'
  const v = position('corp', [
    { kind: 'choice', key: 'spend', label: '', answer: true, pickPurpose: 'optional' },
    { kind: 'choice', key: 'save', label: '', answer: false, pickPurpose: 'optional' },
  ])
  v.focus = { uid: 'lab', id, counters: { agenda: 1 } }
  v.corp.scored.push(v.focus)
  v.run = { server: 'hq', position: 0, phase: 'initiation' }
  assert.equal(recommend(v)?.action, v.actions[1])
  v.corp.scored.push({ ...v.focus, uid: 'other' })
  v.actions[1] = { kind: 'choice', key: 'both', label: '', id, mode: 'skip-window' }
  v.run = { server: 'rd', position: 1, phase: 'initiation' }
  v.servers[1].ice.push({ uid: 'ice', id: 'palisade', rezzed: true })
  assert.equal(recommend(v)?.action, v.actions[1])
})

test('The Corp hint saves the launch until the installed agenda can receive its counters', () => {
  const v = position('corp', [
    { kind: 'credit', key: 'take', label: '' },
    { kind: 'play', key: 'play', label: '', id: 'seamless_launch', card: 'launch' },
    { kind: 'advance', key: 'advance', label: '', id: 'offworld_office', card: 'office' },
  ])
  v.active = 'corp'
  v.phase = 'action'
  v.mission = { id: 'line', progress: [0], targets: ['remote1'] }
  v.corp.clicks = 3
  v.corp.credits = 7
  v.corp.hand.push({ uid: 'launch', id: 'seamless_launch' })
  const site = v.servers[3]
  site.ice.push({ uid: 'ice', id: 'palisade', facedown: true })
  site.root.push({ uid: 'office', id: 'offworld_office', facedown: true, advancement: 4, installedThisTurn: true })
  // Launch always has a target in the ice. Only the agenda changes eligibility.
  assert.notEqual(recommend(v)!.action, v.actions[1])
  delete site.root[0].installedThisTurn
  assert.equal(recommend(v)?.action, v.actions[1])
})
