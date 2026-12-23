import assert from 'node:assert/strict'
import test from 'node:test'
import {
  atCursor, boardEvents, coversEvents, eventByRef, eventCursor, eventPosition, eventRef, eventRewind,
  eventStream, eventsSince,
} from '../../engine/eventWindow.ts'
import { cardOrigin, projectOrigin } from '../../engine/logOrigin.ts'
import { event, msg } from '../../engine/logMessages.ts'
import { History } from '../../engine/transcript.ts'
import { add, exercise, fixture, run } from '../rulings/corpRulingsHelpers.ts'

test('Identical outcomes remain distinct across clipped windows and branches', () => {
  const row = { kind: 'draw', side: 'runner', count: 1, at: 1 } as const
  const first = { ...row, eventId: 'zzzzzzzzzzzzzz' }
  const second = { ...row, eventId: 'aaaaaaaaaaaaaa' }
  const third = { ...row, eventId: 'bbbbbbbbbbbbbb' }
  const start = { eventCount: 2, events: [first, second] }
  const next = { eventCount: 3, events: [second, third] }
  const fork = { eventCount: 2, events: [first, third] }
  const cursor = eventCursor(start)
  const id = eventRef(start, second)
  assert.equal(id, second.eventId)
  assert.equal(eventPosition(next, id), 2)
  assert.equal(eventByRef(next, id), second)
  assert.equal(eventByRef(next, first.eventId), undefined)
  assert.equal(eventByRef(start, 2), undefined)
  assert.equal(eventByRef({ eventCount: 2, events: [row] }, 2), row)
  assert.deepEqual(eventsSince(next, cursor), [third])
  assert.ok(atCursor(start, cursor))
  assert.ok(!atCursor(fork, cursor))
  assert.ok(eventRewind(cursor, fork))
  assert.ok(!coversEvents(fork, cursor))
  const replay = eventStream()
  assert.ok(replay.accept(start) && replay.accept(next))
  assert.ok(!replay.accept(fork))
  assert.ok(!replay.accept({ eventCount: 4, events: [first] }))
})

test('Even a caption projects its own audience’s exact cause and conceals private plays', () => {
  const entry = {
    corp: 4, runner: 3, omni: 5, spectator: 2,
    events: { corp: 'cccccccccccccc', runner: 'rrrrrrrrrrrrrr', omni: 'oooooooooooooo', spectator: 'ssssssssssssss' },
  }
  const source = { ...cardOrigin({ id: 'hedge_fund' }, 'corp'), play: entry }
  assert.deepEqual(projectOrigin({ entry }, 'runner', true), { kind: 'event', event: entry.events.runner })
  assert.deepEqual(projectOrigin(source, 'corp', true), { kind: 'card', id: 'hedge_fund', playEvent: entry.events.corp })
  assert.deepEqual(projectOrigin(source, 'omni'), { kind: 'card', id: 'hedge_fund', playEvent: entry.events.omni })
  assert.deepEqual(projectOrigin(source, 'runner', true), { kind: 'hidden' })
  assert.deepEqual(projectOrigin(source, 'spectator'), { kind: 'hidden' })
})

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
