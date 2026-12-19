import assert from 'node:assert/strict'
import test from 'node:test'
import { boardEvents, coversEvents, eventCursor, eventsSince } from '../../engine/eventWindow.ts'
import { event, msg } from '../../engine/logMessages.ts'
import { History } from '../../engine/transcript.ts'
import { add, exercise, fixture, run } from '../rulings/corpRulingsHelpers.ts'

test('Caption churn cannot age an event out or make it new again', () => {
  const h = new History('runner', () => ({ rule: 'turn' }))
  const cursor = eventCursor(h)
  h.push(event(msg('Draw')), { kind: 'draw', side: 'runner', count: 1 })
  h.endStep()
  const seen = eventCursor(h)
  for (let i = 0; i < 70; i++) {
    h.push(event(msg('Public')))
    h.endStep()
  }
  assert.equal(h.logMessages.length, 18)
  assert.deepEqual(eventCursor(h), seen)
  assert.ok(coversEvents(h, cursor))
  assert.deepEqual(eventsSince(h, seen), [])
  const [draw] = eventsSince(h, cursor)
  assert.equal(draw.kind, 'draw')
  assert.deepEqual(draw.cause, { kind: 'rule', rule: 'turn' })
})

test('An entire silent batch survives until another event arrives, then the oldest events expire', () => {
  const h = new History('corp', () => ({ rule: 'turn' }))
  const opening = eventCursor(h)
  const remove = { kind: 'remove', side: 'corp' } as const
  for (let i = 0; i < 64; i++) h.silent(remove)
  h.endStep()
  const afterBatch = eventCursor(h)
  h.push(event(msg('Public')))
  h.endStep()
  assert.equal(eventsSince(h, opening).length, 64)
  assert.equal(h.eventCount, 64)
  h.silent(remove)
  h.endStep()
  assert.equal(h.events.length, 18)
  assert.equal(h.eventCount, 65)
  assert.equal(eventsSince(h, afterBatch).length, 1)
  assert.equal(coversEvents(h, opening), false)
  assert.equal(coversEvents(h, { eventCount: 47 }), true)
  assert.equal(coversEvents(h, { eventCount: 46 }), false)
  assert.equal(coversEvents(h, { eventCount: 66 }), false)
  assert.deepEqual(eventsSince(h, { eventCount: 66 }), [])
})

test('Repeated private R&D accesses advance only the entitled viewers, even without any captions', () => {
  const g = fixture(true)
  run(g).extra = 1
  add(g, 'spin_doctor', 'deck')
  add(g, 'spin_doctor', 'deck')
  const before = g.frame()
  for (let i = 0; i < 2; i++) exercise(g.breach('rd'))
  for (const side of ['corp', 'runner', 'omni', 'spectator'] as const) {
    const prior = before[side]!
    const current = g.project(side)
    const count = side === 'runner' || side === 'omni' ? 4 : 0
    assert.equal(current.eventCount! - prior.eventCount!, count)
    const stripped = { ...current, logCount: 0, log: [], logMessages: undefined }
    const fresh = boardEvents(prior, stripped)
    assert.equal(fresh.length, count)
    assert.ok(fresh.every(e => e.kind === 'run' && e.access?.id === 'spin_doctor'))
    assert.deepEqual(boardEvents(current, stripped), [])
  }
})
