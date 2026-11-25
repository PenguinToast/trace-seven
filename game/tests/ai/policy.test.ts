import test from 'node:test'
import assert from 'node:assert/strict'
import { fixture, put, rez, add, run } from '../rulings/rigCases.ts'
import { choose, type Memory, type Difficulty } from '../../ai.ts'
import type { Side, View } from '../../types.ts'
import type { Match } from '../../engine.ts'

// Restrict the policy to legal click actions and the deciding seat's projection.
function think(m: Match, side: Side, memory: Memory = {}, level: Difficulty = 'hard') {
  const v: View = {
    ...m.project(side),
    side,
    decision: side,
    active: side,
    phase: 'action',
    prompt: undefined,
    actions: m['basics'](side).map(({ exec, ...a }, i) => ({ ...a, key: String(i) })),
  }
  const key = choose(v, level, { turn: v.turn, ...memory })
  return v.actions.find((a) => a.key === key)!
}
test('Corp keeps a flooded hand until a remote is affordable, even while R&D runs low', () => {
  for (const level of ['easy', 'medium', 'hard'] as const) {
    const m = fixture()
    m.active = 'corp'
    while (m.corp.deck.length > 2) m.corp.deck.pop()
    for (let i = 0; i < 5; i++) add(m, 'offworld_office')
    m.corp.clicks = 2
    m.corp.credits = 5
    assert.notEqual(think(m, 'corp', {}, level).kind, 'play')
    put(m, 'pharos', 'new')
    assert.notEqual(think(m, 'corp', {}, level).kind, 'play')
    m.corp.credits = 11
    assert.equal(think(m, 'corp', {}, level).server, 'remote1')
  }
})
test('Do not reveal a fresh agenda unnecessarily, spend the rez reserve on Pharos, or advance a scorable card', () => {
  const m = fixture()
  m.active = 'corp'
  const wall = put(m, 'pharos', 'new')
  const agenda = put(m, 'offworld_office', 'remote1')
  wall.counters.advancement = 1
  add(m, 'seamless_launch')
  m.corp.credits = 7
  m.corp.clicks = 1
  assert.notEqual(think(m, 'corp', { installedAgenda: true }).kind, 'advance')
  agenda.counters.advancement = 4
  assert.notEqual(think(m, 'corp').card, agenda.uid)
})
test('Take an immediate two-advance score even without a scoring server', () => {
  const m = fixture()
  m.active = 'corp'
  m.corp.clicks = 3
  const f = add(m, 'greenmail')
  assert.equal(think(m, 'corp').card, f.uid)
  const g = put(m, 'greenmail', 'new')
  m.corp.clicks = 2
  assert.equal(think(m, 'corp', { installedAgenda: true }).card, g.uid)
})
test('Expert Runner draws before risking lethal damage at an advanced remote', () => {
  const m = fixture()
  const root = put(m, 'urtica_cipher', 'new')
  root.counters.advancement = 2
  for (let i = 0; i < 3; i++) add(m, 'sure_gamble')
  assert.equal(think(m, 'runner').kind, 'draw')
  add(m, 'sure_gamble')
  assert.equal(think(m, 'runner').server, 'remote1')
})
test('Expert Runner installs a temporary breaker and retries a failed run before the Corp scores', () => {
  const m = fixture()
  const target = put(m, 'offworld_office', 'new')
  target.counters.advancement = 1
  rez(m, 'palisade', 'remote1')
  const drill = add(m, 'mayfly')
  for (let i = 0; i < 4; i++) add(m, 'sure_gamble')
  m.runner.clicks = 2
  const memory = { runs: { remote1: 1 } }
  assert.equal(think(m, 'runner', memory).card, drill.uid)
  put(m, 'mayfly')
  m.runner.clicks = 1
  assert.equal(think(m, 'runner', memory).server, 'remote1')
})

test('Do not spend the remote reserve on R&D when Tread Lightly raises the quoted rez cost', () => {
  const m = fixture()
  put(m, 'palisade', 'new')
  put(m, 'send_a_message', 'remote1')
  const ice = put(m, 'whitespace', 'rd')
  const attack = run(m, ice)
  m.corp.credits = 6
  function decision() {
    const v = m.project('corp')
    v.decision = 'corp'
    v.prompt = undefined
    v.phase = 'approach-ice'
    v.actions = m['paid']('corp', 'approach-ice', true, false).map(({ exec, ...a }, i) => ({
      ...a,
      key: String(i),
    }))
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Leave unrezzed' })
    const key = choose(v, 'hard', {})
    return v.actions.find((a) => a.key === key)?.kind
  }
  assert.equal(decision(), 'rez')
  attack.source = add(m, 'tread_lightly')
  m.move(attack.source, 'other')
  attack.source.marks.resolving = 1
  assert.equal(decision(), 'continue')
})
