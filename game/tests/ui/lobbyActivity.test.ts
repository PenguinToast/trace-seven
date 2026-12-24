import assert from 'node:assert/strict'
import test from 'node:test'
import { canOfferResult, canViewReplay, type Brief, type RoomInfo } from '../../protocol.ts'
import { activeListing } from '../../ui/lobby/activity.ts'

const now = Date.now()
const online = { name: 'Host', online: true, ready: false }
const offline = { name: 'Away', online: false, ready: true }
const room: RoomInfo = { id: 'table', title: 'Practice', format: 'standard', private: false,
  seats: { corp: online }, lastActiveAt: now }

test('a public vacancy stays listed for twelve hours while the host is connected', () => {
  const cutoff = now + 12 * 60 * 60_000
  assert.ok(activeListing(room, cutoff - 1))
  assert.ok(activeListing({ ...room, seats: { runner: online }, viewing: 'off' }, cutoff - 1))
  assert.ok(!activeListing(room, cutoff))
  assert.ok(!activeListing({ ...room, seats: { runner: offline }, spectatorCount: 5 }, now))
  assert.ok(!activeListing({ ...room, lastActiveAt: undefined }, now))
})

test('join alerts cover disconnected public hosts without extending the window or changing other listings', () => {
  const host = { ...offline, mobile: true }
  const vacancy = { ...room, seats: { runner: host } }
  const cutoff = now + 12 * 60 * 60_000
  assert.ok(activeListing(vacancy, cutoff - 1))
  assert.ok(!activeListing(vacancy, cutoff))
  assert.ok(!activeListing({ ...vacancy, seats: { runner: offline } }, now))
  assert.ok(!activeListing({ ...vacancy, seats: { runner: host, corp: offline } }, now))
  assert.ok(!activeListing({ ...vacancy, private: true }, now + 15 * 60_000))
  assert.ok(!activeListing({ ...vacancy, match: 'game' }, now))
})

test('full rooms and games still need recent table activity', () => {
  const full = { ...room, seats: { corp: online, runner: offline } }
  assert.ok(activeListing(full, now + 14 * 60_000))
  assert.ok(!activeListing(full, now + 15 * 60_000))
  const match = { ...room, match: 'game', seats: { corp: offline, runner: online } }
  assert.ok(activeListing(match, now))
  assert.ok(!activeListing(match, now + 15 * 60_000))
  assert.ok(!activeListing({ ...room, status: 'playing' }, now + 15 * 60_000))
})

test('a private listing uses room activity alone, even with public viewing enabled', () => {
  const masked = { ...room, private: true, seats: {}, match: 'game', spectators: true }
  assert.ok(activeListing(masked, now))
  assert.ok(!activeListing(masked, now + 15 * 60_000))
  assert.ok(!activeListing({ ...masked, lastActiveAt: undefined }, now))
})

test('closing an archived room ends its offers without changing replay permissions', () => {
  const game: Brief = {
    id: 'finished', room: room.id, title: room.title, at: now, revision: 8, branch: 0,
    side: 'runner', winner: 'corp', shared: false, share: false, rematch: true,
  }
  assert.ok(canOfferResult(game))
  assert.ok(!canOfferResult({ ...game, replayExpired: true }))
  const old = { ...game, archivedRoom: true }
  assert.ok(!canOfferResult(old))
  assert.ok(canViewReplay(old, 'runner'))
  assert.ok(!canViewReplay(old, 'corp'))
  assert.ok(canViewReplay({ ...old, grantedView: 'corp' }, 'corp'))
  assert.ok(canViewReplay({ ...old, shared: true }, 'omni'))
})
