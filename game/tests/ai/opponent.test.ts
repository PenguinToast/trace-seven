import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { ambushBuffer, responseRisk, tagPunishment } from '../../ai/runner/targets.ts'
import { fixture, add, put } from '../rulings/rigCases.ts'

function action(g: ReturnType<typeof fixture>, side: 'runner' | 'corp' = 'runner') {
  g['current'] = { side, phase: 'action', options: [...g['basics'](side)] }
  return g.project(side)
}

test('Influence counts simultaneous copies once through movement, recursion and hidden access', () => {
  const g = fixture('nbn_reality_plus')
  const m: Memory = {}
  const v = action(g)
  v.corp.discard = [{ id: 'measured_response', uid: 'first' }]
  let x = observeDecision(v, 'hard', m)
  assert.equal(x.opponent!.spent, 4)
  assert.equal(x.opponent!.remaining, 11)
  // The same card can return to HQ and be accessed again with a new handle.
  v.corp.discard = []
  const focus = { id: 'measured_response', uid: 'new' }
  const access = { ...v, phase: 'access', focus }
  for (let i = 0; i < 3; i++) x = observeDecision(access, 'hard', m)
  assert.equal(x.opponent!.spent, 4)
  assert.ok(responseRisk(x, 3, 2, 4))
  v.corp.discard = [{ id: 'measured_response', uid: 'second' }]
  x = observeDecision({ ...access, corp: { ...v.corp, hand: [focus] } }, 'hard', m)
  assert.equal(x.opponent!.spent, 8)
  assert.equal(x.opponent!.possible('measured_response'), 2)
  assert.deepEqual(m.shown, { measured_response: 2 })
})

test('A known splash can still be in HQ at the influence limit, but a spent one cannot be counted twice', () => {
  const v = action(fixture('haas_bioroid_precision_design'))
  v.corp.discard = [
    ...Array.from({ length: 2 }, (_, i) => ({ uid: 'meat' + i, id: 'end_of_the_line' })),
    ...Array.from({ length: 3 }, (_, i) => ({ uid: 'spin' + i, id: 'spin_doctor' })),
  ]
  const m: Memory = {}
  const x = observeDecision(v, 'hard', m)
  assert.equal(x.opponent!.remaining, 4)
  assert.ok(tagPunishment(x))
  const seen = observeDecision({ ...v, phase: 'access', focus: { uid: 'hq', id: 'measured_response' } }, 'hard', m)
  assert.equal(seen.opponent!.remaining, 0)
  assert.equal(tagPunishment(seen), false)
  assert.equal(responseRisk(seen, 3, 0, 4), true)
  assert.equal(seen.opponent!.possible('urtica_cipher'), 0)
  assert.equal(seen.opponent!.possible('hedge_fund'), 3)
  v.corp.discard.push({ uid: 'played', id: 'measured_response' })
  assert.equal(responseRisk(observeDecision(v, 'hard', m), 3, 0, 4), false)
})

test('A revealed ambush stays relevant after it leaves view, without reading a facedown card', () => {
  const g = fixture('nbn_reality_plus')
  const hidden = put(g, 'urtica_cipher', 'new')
  hidden.counters.advancement = 1
  const v = action(g)
  const site = v.servers.find(s => s.id === hidden.server)!
  const m: Memory = {}
  assert.equal(ambushBuffer(observeDecision(v, 'hard', m), site), 0)
  observeDecision({ ...v, phase: 'access', focus: { uid: 'from-hq', id: 'urtica_cipher' } }, 'hard', m)
  assert.equal(ambushBuffer(observeDecision(v, 'hard', m), site), 3)
  assert.equal(ambushBuffer(observeDecision(v, 'hard', {}), site), 0)
})

test('A demonstrated tag plan prompts a last-click survival draw when clearing both tags is impossible', () => {
  const g = fixture('nbn_reality_plus')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.runner.credits = 5
  g.runner.tags = 2
  g.runner.clicks = 1
  const v = action(g)
  v.corp.discard = [{ uid: 'oppo', id: 'oppo_research' }]
  const key = choose(v, 'hard', {})
  assert.equal(v.actions.find(a => a.key === key)?.kind, 'draw')
})

test('Revealed run events change central priorities without adding phantom accesses', () => {
  const g = fixture('nbn_reality_plus', 'zahya_sadeghi_versatile_smuggler')
  add(g, 'sure_gamble')
  const v = action(g, 'corp')
  v.decklist = { hedge_fund: v.corp.deck - 1, offworld_office: 1 }
  v.runner.discard = [{ uid: 'event', id: 'trick_shot' }]
  const m: Memory = {}
  const first = observeDecision(v, 'hard', m)
  assert.equal(first.strategy.multiRD, false)
  assert.ok(first.strategy.repeatRD > 0 && first.strategy.repeatRD < 1)
  assert.equal(first.strategy.multiHQ, false)
  const rd = first.server('rd')!
  const before = first.strategy.breach(rd)
  assert.equal(before?.hit, 1 / v.corp.deck)
  v.runner.discard = []
  const later = observeDecision(v, 'hard', m)
  assert.ok(later.strategy.repeatRD > first.strategy.repeatRD)
  assert.deepEqual(later.strategy.breach(rd), before)
  assert.equal(observeDecision(v, 'hard', {}).strategy.repeatRD, 0)
  v.runner.discard = Array.from({ length: 3 }, (_, i) => ({ uid: String(i), id: 'trick_shot' }))
  assert.equal(observeDecision(v, 'hard', m).strategy.repeatRD, 0)
})
