import assert from 'node:assert/strict'
import test from 'node:test'
import type { Snapshot } from '../../protocol.ts'
import { decodeLiveFrame, decodeLiveView } from '../../ui/liveMessages.ts'
import { receiveBoard } from '../../ui/seatBoards.ts'
import { socketTraces } from '../../ui/socketTraces.ts'
import { fixture } from '../rulings/corpRulingsHelpers.ts'

const match = 'A_2-b6'.repeat(4), other = 'b'.repeat(24)
const greeting = { socketTraces: true, connectionId: 'server-issued.id.signature' }
function channel() {
  const sent: unknown[] = []
  return { readyState: 1, bufferedAmount: 0, sent, send(raw: string) { sent.push(JSON.parse(raw)) } }
}
function board(revision: number, id = match): Snapshot {
  return {
    brief: { id, revision, title: id, side: 'runner', branch: 0, at: 1, shared: false, share: false, rematch: false },
    view: fixture().frame().runner, undo: false, watchKey: 'private',
  }
}
const stamp = (revision: number, hidden = false) => ({ match, revision, hidden })

test('a page exit differs from backgrounding and clears on back/forward cache restoration', () => {
  const ws = channel(), trace = socketTraces(() => 0, () => true)
  trace.connected(ws, greeting)
  const seat = trace.follow('watch', match)
  const current = board(2)
  seat.opened(ws, current)
  trace.committed({ [match]: current })
  trace.page({ type: 'pagehide' } as PageTransitionEvent)
  trace.visibility()
  trace.page({ type: 'pageshow' } as PageTransitionEvent)
  assert.deepEqual(ws.sent, [
    { boardSeen: stamp(2, true) }, { boardSeen: { ...stamp(2, true), leaving: true } }, { boardSeen: stamp(2, true) },
  ])
})

test('only a fresh authorized board accepted by the active seat counts, including a reissued view at the same revision', () => {
  const ws = channel(), trace = socketTraces(() => 0, () => false)
  trace.connected(ws, greeting)
  const old = trace.follow('watch', match)
  const seat = trace.follow('watch', match)
  const retained = board(4)
  const boards = { [match]: retained }
  old.stop()
  old.opened(ws, retained)
  trace.pushed(ws, retained)
  trace.committed(boards)
  const bad = board(4)
  const view = { ...bad.view, log: undefined, logMessages: [{}] }
  assert.throws(() => seat.opened(ws, { ...bad, view: decodeLiveView(view) }), /Invalid recorded message/)
  trace.pushed(ws, retained)
  trace.committed(boards)
  const stale = board(3)
  seat.opened(ws, stale)
  trace.committed(receiveBoard(boards, match, stale))
  const fresh = decodeLiveFrame({ value: board(4) }).value
  seat.opened(ws, fresh)
  trace.committed(boards)
  assert.equal(ws.sent.length, 0)
  const current = receiveBoard(boards, match, fresh)
  trace.committed(current)
  const background = board(7, other)
  trace.pushed(ws, background)
  trace.committed(receiveBoard(current, match, background))
  const next = board(5)
  trace.pushed(ws, next)
  trace.committed(receiveBoard(current, match, next))
  trace.pushed(ws, fresh)
  trace.committed(current)
  seat.stop()
  trace.pushed(ws, next)
  trace.committed({ [match]: next })
  assert.deepEqual(ws.sent, [{ boardSeen: stamp(4) }, { boardSeen: stamp(5) }, { boardSeen: null }])
})

test('failed reconnects preserve the signed predecessor and measure until the first fresh board, even across another loss after hello', () => {
  let now = 100, hidden = false, pending = 3
  const trace = socketTraces(() => pending, () => hidden, () => now)
  const first = channel(), replacement = channel(), last = channel()
  const seat = trace.follow('watch', match)
  const live = board(5)
  trace.connected(first, greeting)
  seat.opened(first, live)
  trace.committed({ [match]: live })
  trace.pause(first)
  hidden = true
  trace.visibility()
  now = 120
  trace.disconnected(first)
  hidden = false
  pending = 1
  now = 240
  assert.deepEqual(trace.hello(), {
    socketTraces: true, resumeSocket: { previous: greeting.connectionId, elapsedMs: 120, pending: 3, hidden: true },
  })
  trace.disconnected(channel())
  now = 350
  assert.deepEqual(trace.hello().resumeSocket, { previous: greeting.connectionId, elapsedMs: 230, pending: 3, hidden: true })
  trace.connected(replacement, { ...greeting, connectionId: 'replacement' })
  trace.disconnected(first)
  trace.pushed(replacement, live)
  trace.committed({ [match]: live })
  trace.disconnected(replacement)
  seat.stop()
  now = 420
  assert.deepEqual(trace.hello().resumeSocket, { previous: 'replacement', elapsedMs: 70, pending: 1, hidden: false })
  trace.connected(last, greeting)
  const renewed = trace.follow('watch', match)
  renewed.opened(replacement, live)
  trace.committed({ [match]: live })
  const fresh = board(5)
  renewed.opened(last, fresh)
  trace.committed({ [match]: live })
  pending = 2
  now = 480
  trace.committed({ [match]: fresh })
  hidden = true
  trace.visibility()
  trace.visibility()
  assert.deepEqual(first.sent, [{ boardSeen: stamp(5) }])
  assert.deepEqual(replacement.sent, [])
  assert.deepEqual(last.sent, [
    { boardSeen: { ...stamp(5), elapsedMs: 360, pending: 2 } },
    { boardSeen: stamp(5, true) },
  ])
})

test('spectator and admin feeds stay separate from seat pushes and clear on revocation or route cleanup', () => {
  const ws = channel(), trace = socketTraces(() => 0, () => false)
  trace.connected(ws, greeting)
  const observer = trace.follow('spectate', match)
  const spectator = { corp: 'North', runner: 'South' }
  const watching = { ...board(1), spectator }
  observer.opened(ws, watching)
  trace.committed({}, watching)
  const seat = board(2)
  trace.pushed(ws, seat)
  trace.committed({ [match]: seat })
  const advanced = { ...seat, spectator }
  trace.pushed(ws, advanced)
  trace.committed({}, advanced)
  trace.closed('spectate', match)
  const admin = trace.follow('adminSpectate', match)
  observer.stop()
  admin.opened(ws, { ...advanced, admin: true })
  trace.pushed(ws, { ...board(3), spectator })
  trace.pushed(ws, { ...board(4), spectator, admin: true })
  admin.stop()
  assert.deepEqual(ws.sent, [
    { boardSeen: stamp(1) }, { boardSeen: stamp(2) }, { boardSeen: null },
    { boardSeen: stamp(2) }, { boardSeen: stamp(4) }, { boardSeen: null },
  ])
})

test('legacy servers and new sessions never inherit a board or prior credentials', () => {
  const trace = socketTraces(() => 0, () => false)
  const seat = trace.follow('watch', match)
  const first = channel(), legacy = channel()
  trace.connected(first, greeting)
  trace.disconnected(first)
  assert.equal(trace.hello().resumeSocket?.previous, greeting.connectionId)
  const cleanHello = { socketTraces: true }
  assert.deepEqual(JSON.parse(JSON.stringify(socketTraces(() => 0).hello())), cleanHello)
  trace.connected(legacy, { connectionId: 'unsupported' })
  const fresh = board(1)
  seat.opened(legacy, fresh)
  trace.committed({ [match]: fresh })
  seat.stop()
  trace.disconnected(legacy)
  assert.deepEqual(legacy.sent, [])
  assert.deepEqual(JSON.parse(JSON.stringify(trace.hello())), cleanHello)
})

test('a diagnostic send failure cannot fail a subscription or queue a retry on a different table', () => {
  const trace = socketTraces(() => 0, () => false)
  const ws = channel()
  trace.connected(ws, greeting)
  const seat = trace.follow('watch', match)
  const fresh = board(1)
  seat.opened(ws, fresh)
  ws.send = () => { throw new Error('closed') }
  trace.committed({ [match]: fresh })
  trace.disconnected(ws)
  seat.stop()
  const next = channel()
  trace.connected(next, greeting)
  const elsewhere = board(2, other)
  trace.follow('watch', other).opened(next, elsewhere)
  trace.committed({ [other]: elsewhere })
  assert.deepEqual(next.sent, [{ boardSeen: { ...stamp(2), match: other } }])
})
