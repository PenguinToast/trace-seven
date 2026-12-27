import assert from 'node:assert/strict'
import test from 'node:test'
import {
  atCursor, coversEvents, eventByRef, eventCursor, eventPosition, eventRef, eventRewind,
  eventStream, eventsSince,
} from '../../engine/eventWindow.ts'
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
