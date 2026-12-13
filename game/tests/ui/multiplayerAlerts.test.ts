import assert from 'node:assert/strict'
import test from 'node:test'
import type { Lobby, RoomInfo } from '../../protocol.ts'
import { alertLimiter, multiplayerAlerts as alertFor, type MultiplayerAlert } from '../../ui/audio/alerts.ts'

const corp = { name: 'Celia', online: true, ready: false }
const runner = { name: 'Iara', online: true, ready: false }
const waiting: RoomInfo = {
  id: 'room', title: 'Evening', format: 'standard', private: true, side: 'corp', seats: { corp },
}
const pair: RoomInfo = { ...waiting, seats: { corp, runner }, chatId: 'pair', chat: [] }
const lobby = (...rooms: RoomInfo[]): Lobby => ({ rooms, games: [] })
const listening = (lobby: Lobby, lobbySession = 1, target?: string | null) => ({ lobby, lobbySession, target, user: corp.name })
const alerts = (before: Lobby, after: Lobby, target?: string | null) =>
  alertFor(listening(before, 1, target), listening(after, 1, target))

function expectAlerts(result: ReturnType<typeof alertFor>, sound?: MultiplayerAlert, ...joins: string[]) {
  assert.equal(result.sound, sound)
  assert.deepEqual(result.joins, joins)
}

test('A ready alert survives a direct deal without ringing for the player who clicked Ready', () => {
  const prepared = { ...pair, seats: { corp: { ...corp, ready: true }, runner } }
  const deal = { ...prepared, match: 'g', seats: { ...prepared.seats, runner: { ...runner, ready: true } }, chatId: undefined }
  expectAlerts(alerts(lobby(waiting), lobby(pair), pair.id), 'join')
  expectAlerts(alerts(lobby(pair), lobby(prepared), pair.id))
  expectAlerts(alerts(lobby(prepared), lobby(deal), pair.id), 'ready')
  expectAlerts(alerts(lobby(deal), lobby(deal), pair.id))
  const opponent = (r: RoomInfo) => lobby({ ...r, side: 'runner' })
  expectAlerts(alerts(opponent(pair), opponent(prepared), pair.id), 'ready')
  expectAlerts(alerts(opponent(prepared), opponent(deal), pair.id))
  // A reconnect can skip the intermediate snapshot with both seats filled.
  const solo = lobby({ ...waiting, seats: { corp: prepared.seats.corp } })
  expectAlerts(alerts(solo, lobby(deal), pair.id), 'ready')
  expectAlerts(alerts(solo, lobby(deal)), 'join', pair.id)
  expectAlerts(alertFor(listening(solo, 1, null), listening(lobby(deal), 2, null)), 'join', pair.id)
})

test('Every new opponent gets a notice except at the room already on screen', () => {
  const second: RoomInfo = { ...waiting, id: 'other', side: 'runner', seats: { runner: corp } }
  const before = lobby(waiting, second)
  const after = lobby(pair, { ...second, seats: { ...second.seats, corp: runner } })
  expectAlerts(alerts(before, after, null), 'join', pair.id, second.id)
  expectAlerts(alerts(before, after, pair.id), 'join', second.id)
  expectAlerts(alertFor(listening(before, 1, pair.id), listening(after, 2)), 'join', pair.id, second.id)
  expectAlerts(alertFor(listening(before, 1, null), listening(after, 1, second.id)), 'join', pair.id)
  expectAlerts(alertFor(listening(after, 1, null), listening(after, 2)))
})

test('Taking or switching seats, a rematch, and room activity are not opponent joins', () => {
  const visitor = { ...waiting, side: undefined, seats: { runner } }
  expectAlerts(alerts(lobby(visitor), lobby(pair), null))
  expectAlerts(alerts(lobby(waiting), lobby({ ...pair, side: 'runner', seats: { runner: corp, corp: runner } }), null))
  expectAlerts(alerts(lobby({ ...pair, match: 'game', chatId: undefined }), lobby(pair), null))
  expectAlerts(alerts(lobby(pair), lobby({ ...pair, lastActiveAt: 1000, spectatorCount: 1 }), null))
})

test('Chat and readiness stay quiet outside the directory or relevant room', () => {
  const before = { ...lobby(pair), chat: [] }
  const line = { n: 1, at: 2, name: runner.name, text: 'Hi' }
  const after = { ...lobby({ ...pair, chat: [line], seats: { corp, runner: { ...runner, ready: true } } }), chat: [line] }
  expectAlerts(alerts(before, after, null))
  expectAlerts(alerts(before, after, 'other'))
  expectAlerts(alertFor(listening(before, 1, null), listening(after)))
})

test('Only the directory announces new public seats', () => {
  const table = { ...waiting, side: undefined, private: false }
  const elsewhere = { ...pair, id: 'other' }
  expectAlerts(alerts(lobby(), lobby(table)), 'join')
  expectAlerts(alerts(lobby(), lobby(waiting)))
  expectAlerts(alerts(lobby(), lobby({ ...table, ...pair, side: undefined, private: false })))
  expectAlerts(alerts(lobby(elsewhere), lobby(elsewhere, table), 'other'))
  expectAlerts(alerts(lobby(), lobby(table), null))
  const away = { ...pair, seats: { corp, runner: { ...runner, online: false } } }
  expectAlerts(alerts(lobby(away), lobby(pair)))
})

test('Room chat announces spectators before the second seat fills and ignores echoes in a batch', () => {
  const spectator = { n: 64, at: 1, name: 'Luz', text: 'Hi' }
  const solo = { ...waiting, spectators: true, chatId: 'one', chat: [] }
  expectAlerts(alerts(lobby(solo), lobby({ ...solo, chat: [spectator] })), 'chat')
  const prior = { ...pair, chat: [spectator] }
  const reply = { ...pair, chat: [{ n: 65, at: 2, name: corp.name, side: 'corp' as const, text: 'Hi there', mine: true }] }
  const batch = { ...pair, chat: [{ ...spectator, n: 66, text: 'Ready?' }, { ...reply.chat[0], n: 67 }] }
  expectAlerts(alerts(lobby(pair), lobby(prior)), 'chat')
  expectAlerts(alerts(lobby(prior), lobby(reply)))
  expectAlerts(alerts(lobby(reply), lobby(batch)), 'chat')
  expectAlerts(alerts(lobby(batch), lobby(batch)))
  expectAlerts(alerts(lobby(batch), lobby({ ...pair, chatId: 'new pair' })), 'join', pair.id)
})

test('Public chat subscription and own messages are silent, including after re-entry', () => {
  const first = { n: 29, at: 2, name: 'Luz', text: 'Any tables?' }
  const history = { ...lobby(), chat: [first] }
  const response = { ...lobby(), chat: [first, { ...first, n: 30, mine: true }] }
  const next = { ...lobby(), chat: [{ ...first, n: 31 }] }
  expectAlerts(alerts(lobby(), history))
  expectAlerts(alerts(history, response))
  expectAlerts(alerts(response, next), 'chat')
  expectAlerts(alerts(response, next, pair.id))
  expectAlerts(alerts(lobby(), next))
})

test('Reconnecting announces a new opponent, private message or deal at a known seat exactly once', () => {
  const joined = listening(lobby(pair), 2)
  expectAlerts(alertFor(listening(lobby(waiting)), joined), 'join', pair.id)
  expectAlerts(alertFor(joined, listening(lobby(pair), 3)))
  const message = { ...pair, chat: [{ n: 1, at: 1, name: runner.name, side: 'runner' as const, text: 'Still here?' }] }
  expectAlerts(alertFor(joined, listening(lobby(message), 3)), 'chat')
  expectAlerts(alertFor(listening(lobby(message), 3), listening(lobby(message), 4)))
  const ready = { ...pair, seats: { corp: { ...corp, ready: true }, runner } }
  const deal = { ...ready, match: 'game', chatId: undefined, seats: { ...ready.seats, runner: { ...runner, ready: true } } }
  expectAlerts(alertFor(listening(lobby(ready), 1, pair.id), listening(lobby(deal), 2, pair.id)), 'ready')
  expectAlerts(alertFor(listening(lobby(deal), 2), listening(lobby(deal), 3)))
})

test('A new connection never announces past directory activity or another account’s tables', () => {
  const table = { ...waiting, id: 'public', private: false, side: undefined }
  const directory = { ...lobby(table, pair), chat: [{ n: 9, at: 2, name: 'Luz', text: 'Play?' }] }
  const history = listening(directory, 2)
  expectAlerts(alertFor(listening({ ...lobby(), chat: [] }), history))
  expectAlerts(alertFor(listening(lobby(waiting), 0), history))
  expectAlerts(alertFor(listening(lobby(waiting)), { ...history, user: 'Beto' }))
  expectAlerts(alertFor(listening(lobby(waiting)), { ...history, user: null }))
  expectAlerts(alertFor(listening(lobby(waiting)), { ...history, lobbySession: 0 }))
  expectAlerts(alertFor(history, history))
})

test('Rapid toggles and new tables share a cooldown only with the same kind of sound', () => {
  const ring = alertLimiter()
  for (const tone of ['join', 'ready', 'chat'] as const) {
    assert.equal(ring(tone, 0), true)
    assert.equal(ring(tone, 150), false)
    assert.equal(ring(tone, 1100), false)
    assert.equal(ring(tone, 1200), true)
  }
  assert.equal(alertLimiter()('join', 1250), true)
})
