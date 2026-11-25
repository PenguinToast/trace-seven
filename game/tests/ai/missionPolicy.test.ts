import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, add, put, rez } from '../rulings/rigCases.ts'
import { choose, type Memory } from '../../ai.ts'
import { goal } from '../../story/setup.ts'
import type { View, Side, MissionView } from '../../types.ts'

function position(g: ReturnType<typeof fixture>, side: Side, mission?: MissionView): View {
  g.active = side
  return {
    ...g.project(side),
    side,
    mission,
    decision: side,
    phase: 'action',
    prompt: undefined,
    focus: undefined,
    actions: g['basics'](side).map(({ exec, ...action }, i) => ({ ...action, key: String(i) })),
  }
}

function pick(v: View, m: Memory = {}) {
  const key = choose(v, 'hard', m)
  return v.actions.find((a) => a.key === key)!
}

test('Attacking an empty Archives again can finish the seal mission but has no ordinary payoff', () => {
  const g = fixture()
  const v = position(g, 'runner', { id: 'seal', progress: [2, goal.breaches - 1], targets: ['archives'] })
  const memory = () => ({ turn: v.turn, runs: { archives: 2 }, reached: { archives: true } })
  assert.equal(pick(v, memory()).server, 'archives')
  assert.notEqual(pick({ ...v, mission: undefined }, memory()).server, 'archives')
})

test('When a breach completes the receipt, install a matching breaker instead of running into known ice', () => {
  const g = fixture()
  rez(g, 'palisade', 'archives')
  const breaker = add(g, 'cleaver')
  const v = position(g, 'runner', { id: 'receipt', progress: [1], targets: ['archives'] })
  assert.equal(pick(v).card, breaker.uid)
})

test('The license rewards clearing the last tag and ending the turn without making another run', () => {
  const g = fixture()
  g.runner.tags = 1
  const v = position(g, 'runner', { id: 'license', progress: [goal.license, 1, 1], targets: [] })
  v.runner.points = goal.license
  assert.equal(pick(v).kind, 'remove-tag')
  v.runner.tags = 0
  v.mission!.progress[2] = 0
  v.actions.push({ kind: 'end-turn', label: 'End turn', key: 'end' })
  assert.equal(pick(v).kind, 'end-turn')
})

test('The Corp protects an empty vault rather than an ordinary central with the only ice in HQ', () => {
  const g = fixture()
  add(g, 'palisade')
  const v = position(g, 'corp', { id: 'vault', progress: [1, 0], targets: ['hq'] })
  assert.equal(pick(v).server, 'hq')
  assert.notEqual(pick({ ...v, mission: undefined }).server, 'hq')
})

test('Skip expensive outer ice when only the inner barrier can prevent a decisive breach', () => {
  const g = fixture()
  const inner = put(g, 'palisade', 'archives'),
    outer = put(g, 'bran_1_0', 'archives')
  g.corp.credits = 6
  const v = position(g, 'corp', { id: 'seal', progress: [2, goal.breaches - 1], targets: ['archives'] })
  v.run = { server: 'archives', position: 2, phase: 'approach-ice', ice: outer.uid }
  v.actions = [
    { kind: 'rez', label: 'Rez', key: 'rez', card: outer.uid },
    { kind: 'continue', label: 'Continue', key: 'pass' },
  ]
  assert.equal(pick(v).key, 'pass')
  v.run.ice = inner.uid
  v.run.position = 1
  v.actions[0].card = inner.uid
  assert.equal(pick(v).key, 'rez')
})

test('An immediate score goes to the uncounted ballot remote', () => {
  const g = fixture()
  const first = put(g, 'palisade', 'new'),
    next = put(g, 'palisade', 'new')
  add(g, 'project_yagi_uda')
  const v = position(g, 'corp', { id: 'ballots', progress: [1], targets: [next.server!] })
  const target = pick(v)
  assert.equal(target.id, 'project_yagi_uda')
  assert.notEqual(target.server, first.server)
})

test('A known signing instruction behind impassable ice can be trashed through Pinhole Threading', () => {
  const g = fixture()
  const wall = rez(g, 'palisade', 'new')
  rez(g, 'nico_campaign', wall.server)
  const event = add(g, 'pinhole_threading')
  const v = position(g, 'runner', { id: 'envelopes', progress: [2], targets: [wall.server!] })
  assert.equal(pick(v).card, event.uid)
})
