import assert from 'node:assert/strict'
import test from 'node:test'
import type { Lobby, RoomInfo } from '../../protocol.ts'
import { alertLimiter, lobbyAlert as alertFor } from '../../ui/audio/alerts.ts'

const corp = { name: 'Celia', online: true, ready: false }
const runner = { name: 'Iara', online: true, ready: false }
const waiting: RoomInfo = {
  id: 'room', title: 'Evening', format: 'standard', private: true, side: 'corp', seats: { corp },
}
const pair: RoomInfo = { ...waiting, seats: { corp, runner }, chatId: 'pair', chat: [] }
const lobby = (...rooms: RoomInfo[]): Lobby => ({ rooms, games: [] })
const listening = (lobby: Lobby, lobbySession = 1, target?: string) => ({ lobby, lobbySession, target, user: corp.name })
const lobbyAlert = (before: Lobby, after: Lobby, target?: string) =>
  alertFor(listening(before, 1, target), listening(after, 1, target))

test('A ready alert survives a direct deal without ringing for the player who clicked Ready', () => {
  const prepared = { ...pair, seats: { corp: { ...corp, ready: true }, runner } }
  const deal = { ...prepared, match: 'g', seats: { ...prepared.seats, runner: { ...runner, ready: true } }, chatId: undefined }
  assert.equal(lobbyAlert(lobby(waiting), lobby(pair), pair.id), 'join')
  assert.equal(lobbyAlert(lobby(pair), lobby(prepared), pair.id), undefined)
  assert.equal(lobbyAlert(lobby(prepared), lobby(deal), pair.id), 'ready')
  assert.equal(lobbyAlert(lobby(deal), lobby(deal), pair.id), undefined)
  const opponent = (r: RoomInfo) => lobby({ ...r, side: 'runner' })
  assert.equal(lobbyAlert(opponent(pair), opponent(prepared), pair.id), 'ready')
  assert.equal(lobbyAlert(opponent(prepared), opponent(deal), pair.id), undefined)
})

test('Only the directory announces new public seats and other waiting tables', () => {
  const table = { ...waiting, side: undefined, private: false }
  const elsewhere = { ...pair, id: 'other' }
  assert.equal(lobbyAlert(lobby(), lobby(table)), 'join')
  assert.equal(lobbyAlert(lobby(), lobby(waiting)), undefined)
  assert.equal(lobbyAlert(lobby(), lobby({ ...table, ...pair, side: undefined, private: false })), undefined)
  assert.equal(lobbyAlert(lobby(elsewhere), lobby(elsewhere, table), 'other'), undefined)
  assert.equal(lobbyAlert(lobby(elsewhere, waiting), lobby(elsewhere, pair)), 'join')
  assert.equal(lobbyAlert(lobby(elsewhere, waiting), lobby(elsewhere, pair), 'other'), undefined)
  const away = { ...pair, seats: { corp, runner: { ...runner, online: false } } }
  assert.equal(lobbyAlert(lobby(away), lobby(pair)), undefined)
})

test('Private chat tracks the current pair, message numbers and echoes within batched updates', () => {
  const prior = { ...pair, chat: [{ n: 64, side: 'runner' as const, text: 'Hi' }] }
  const reply = { ...pair, chat: [{ n: 65, side: 'corp' as const, text: 'Hi there' }] }
  const batch = { ...pair, chat: [{ n: 66, side: 'runner' as const, text: 'Ready?' }, { ...reply.chat[0], n: 67 }] }
  assert.equal(lobbyAlert(lobby(pair), lobby(prior)), 'chat')
  assert.equal(lobbyAlert(lobby(prior), lobby(reply)), undefined)
  assert.equal(lobbyAlert(lobby(reply), lobby(batch)), 'chat')
  assert.equal(lobbyAlert(lobby(batch), lobby(batch)), undefined)
  assert.equal(lobbyAlert(lobby(batch), lobby({ ...pair, chatId: 'new pair' })), 'join')
})

test('Public chat subscription and own messages are silent, including after re-entry', () => {
  const first = { n: 29, at: 2, name: 'Luz', text: 'Any tables?' }
  const history = { ...lobby(), chat: [first] }
  const response = { ...lobby(), chat: [first, { ...first, n: 30, mine: true }] }
  const next = { ...lobby(), chat: [{ ...first, n: 31 }] }
  assert.equal(lobbyAlert(lobby(), history), undefined)
  assert.equal(lobbyAlert(history, response), undefined)
  assert.equal(lobbyAlert(response, next), 'chat')
  assert.equal(lobbyAlert(response, next, pair.id), undefined)
  assert.equal(lobbyAlert(lobby(), next), undefined)
})

test('Reconnecting announces a new opponent, private message or deal at a known seat exactly once', () => {
  const joined = listening(lobby(pair), 2)
  assert.equal(alertFor(listening(lobby(waiting)), joined), 'join')
  assert.equal(alertFor(joined, listening(lobby(pair), 3)), undefined)
  const message = { ...pair, chat: [{ n: 1, side: 'runner' as const, text: 'Still here?' }] }
  assert.equal(alertFor(joined, listening(lobby(message), 3)), 'chat')
  assert.equal(alertFor(listening(lobby(message), 3), listening(lobby(message), 4)), undefined)
  const ready = { ...pair, seats: { corp: { ...corp, ready: true }, runner } }
  const deal = { ...ready, match: 'game', chatId: undefined, seats: { ...ready.seats, runner: { ...runner, ready: true } } }
  assert.equal(alertFor(listening(lobby(ready), 1, pair.id), listening(lobby(deal), 2, pair.id)), 'ready')
  assert.equal(alertFor(listening(lobby(deal), 2), listening(lobby(deal), 3)), undefined)
})

test('A new connection never announces past directory activity, a different user or a different view', () => {
  const table = { ...waiting, id: 'public', private: false, side: undefined }
  const directory = { ...lobby(table, pair), chat: [{ n: 9, at: 2, name: 'Luz', text: 'Play?' }] }
  const history = listening(directory, 2)
  assert.equal(alertFor(listening({ ...lobby(), chat: [] }), history), undefined)
  assert.equal(alertFor(listening(lobby(waiting), 0), history), undefined)
  assert.equal(alertFor(listening(lobby(waiting)), { ...history, user: 'Beto' }), undefined)
  assert.equal(alertFor(listening(lobby(waiting), 1, pair.id), history), undefined)
  assert.equal(alertFor(history, history), undefined)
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
