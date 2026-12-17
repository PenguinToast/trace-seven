import assert from 'node:assert/strict'
import test from 'node:test'
import pg from 'pg'
import { matchStore } from '../../server/matchStore.ts'
import { sweepWaitingRooms } from '../../server/rooms.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextPush, session, testDB } from './testServer.ts'

const day = 24 * 60 * 60_000
const setup = { format: 'starter', side: 'corp', private: false }

test('site activity only renews a public vacancy for its current seat holder', async t => {
  const { peer, db } = await localServer(t)
  const host = await peer('host'), other = await peer('other')
  const store = matchStore(db)
  const old = Date.now() - day / 2
  async function renew(room: string, player = host) {
    await store.saveRoom({ ...await store.get('rooms', room), lastActiveAt: old })
    await player.send('roomActive', { room, openOnly: true })
    return (await store.get('rooms', room)).lastActiveAt! > old
  }
  const room = await host.send('room', { ...setup, spectators: 'off' })
  assert.ok(await renew(room))
  await other.send('join', { room, side: 'runner' })
  assert.ok(!await renew(room))
  await host.send('leave', { room })
  await assert.rejects(host.send('roomActive', { room, openOnly: true }))
  assert.ok(await renew(room, other))
  const reserved = await host.send('room', { ...setup, private: true, spectators: 'public' })
  assert.ok(!await renew(reserved))
})

test('only seated visits and actions renew a waiting room, including after a legacy grace period begins', async t => {
  const { peer, db } = await localServer(t)
  const [host, viewer] = [await peer('host'), await peer('viewer')]
  const store = matchStore(db)
  const room = await host.send('room', setup)
  const get = () => store.get('rooms', room)
  const old = await get()
  assert.ok(old.lastActiveAt)
  delete old.lastActiveAt
  await store.saveRoom(old)
  const start = Date.now() - day
  assert.deepEqual(await sweepWaitingRooms(db, start), [])
  assert.equal((await get()).graceStartedAt, start)
  assert.deepEqual(await sweepWaitingRooms(db, start + day - 1), [])
  assert.equal((await viewer.send('inspect', { room })).lastActiveAt, undefined)
  await viewer.send('followSpectators', { room, watch: true })
  await viewer.send('spectatorChat', { room, text: 'Anyone here?' })
  await assert.rejects(viewer.send('roomActive', { room }))
  assert.equal((await get()).lastActiveAt, undefined)
  await host.send('roomActive', { room, lastActiveAt: start + 2 * day })
  const active = await get()
  assert.equal(active.graceStartedAt, undefined)
  assert.ok(active.lastActiveAt && active.lastActiveAt <= Date.now())
  await host.send('roomActive', { room }, 'repeat-visit')
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE id='repeat-visit'")).rowCount, 0)
  assert.deepEqual(await sweepWaitingRooms(db, start + day), [])
  await store.saveRoom({ ...active, lastActiveAt: start })
  await host.send('roomChat', { room, chatId: active.chatId, text: 'Yes' })
  const renewed = (await get()).lastActiveAt!
  assert.ok(renewed > start)
  assert.deepEqual(await sweepWaitingRooms(db, renewed + day - 1), [])
  assert.deepEqual(await sweepWaitingRooms(db, renewed + day), [room])
  await assert.rejects(host.send('roomActive', { room }), /unavailable/)
})

test('cleanup skips a busy room, preserves the deal and gives an accepted rematch its own lifetime', async t => {
  const database = await testDB(t)
  const { peer, db } = await localServer(t, {}, database)
  const [a, b] = [await peer('a'), await peer('b')]
  const room = await a.send('room', setup)
  const store = matchStore(db)
  await b.send('join', { room, side: 'runner' })
  const ready = { room, ready: true, spectators: true }
  await a.send('ready', ready)
  await store.saveRoom({ ...await store.get('rooms', room), lastActiveAt: Date.now() - day })
  const other = new pg.Client({ connectionString: database.url })
  await other.connect()
  try {
    await store.write(async () => {
      await store.get('rooms', room)
      assert.deepEqual(await sweepWaitingRooms(other), [])
    })
  } finally {
    await other.end()
  }
  await b.send('ready', ready)
  const { match, lastActiveAt } = await a.send('inspect', { room })
  assert.equal((await store.get('rooms', room)).lastActiveAt, undefined)
  assert.ok(lastActiveAt > Date.now() - day)
  assert.deepEqual(await sweepWaitingRooms(db, Date.now() + day), [])
  const { move, watch, stamp } = session(match)
  await move(a, 'concede')
  assert.deepEqual(await sweepWaitingRooms(db, Date.now() + day), [])
  for (const p of [a, b]) await p.send('rematch', stamp(await watch(p)))
  assert.deepEqual(await sweepWaitingRooms(db), [])
  assert.deepEqual(await sweepWaitingRooms(db, Date.now() + day), [room])
  assert.ok((await watch(a)).brief.winner)
})

test('moves, player chat and accepted rewinds revive a private game across replicas without exposing its seats', { timeout: 30_000 }, async t => {
  const { left, right, db } = await accountNodes(t)
  const [corp, runner] = [await left.peer('corp'), await left.peer('runner')]
  const room = await corp.send('room', { ...setup, private: true, spectators: true })
  await runner.send('join', { room, side: 'runner' })
  for (const player of [corp, runner]) await player.send('ready', { room, ready: true, spectators: true })
  const { match } = await corp.send('inspect', { room })
  const { move, watch, stamp } = session(match)
  const store = matchStore(db)
  const old = Math.floor((Date.now() - day) / 60_000) * 60_000
  const age = async (legacy = false) => store.save({
    ...await store.get('matches', match), at: old + 1234, lastActiveAt: legacy ? undefined : old,
  })
  await age(true)
  const viewer = await right.peer('viewer')
  const invite = await viewer.send('inspect', { room })
  const [listing] = viewer.lobby().rooms
  assert.equal(listing.lastActiveAt, old)
  assert.equal(invite.lastActiveAt, old)
  await viewer.send('spectate', { match, watchKey: invite.watchKey })
  await viewer.send('spectatorChat', { match, text: 'Any news?' })
  // Off-turn preferences are coalesced. On-turn preferences can have a frame.
  for (const player of [runner, corp]) await move(player, 'funding')
  assert.equal((await corp.send('inspect', { room })).lastActiveAt, old)

  async function revives(play: () => Promise<unknown>) {
    const pushed = nextPush(viewer.ws, e => e.rooms?.find(r => r.id === listing.id && r.lastActiveAt! > old))
    await play()
    const fresh = await pushed
    assert.equal(fresh.lastActiveAt! % 60_000, 0)
    assert.equal(fresh.match, undefined)
    assert.deepEqual(fresh.seats, {})
    assert.equal(fresh.lastActiveAt, (await corp.send('inspect', { room })).lastActiveAt)
    assert.ok(!('lastActiveAt' in (await watch(corp)).brief))
  }
  const before = (await watch(corp)).brief.revision
  // On each pod a move reaches the table before its activity-only listing.
  const firstUpdates = [corp, viewer].map(player => nextPush(player.ws, ({ snapshot, rooms }) => {
    if (snapshot && snapshot.brief.id === match && snapshot.brief.revision > before) return 'board'
    if (rooms?.some(r => r.lastActiveAt! > old)) return 'directory'
  }))
  await revives(() => move(corp, 'keep'))
  assert.deepEqual(await Promise.all(firstUpdates), ['board', 'board'])
  await age()
  await revives(() => runner.send('chat', { match, text: 'Here!' }))
  await age()
  await runner.send('rewind', { ...stamp(await watch(runner)), to: 0 })
  assert.equal((await corp.send('inspect', { room })).lastActiveAt, old)
  const offer = await watch(corp)
  await revives(() => corp.send('answer', { ...stamp(offer), proposal: offer.rewind!.proposal, agree: true }))
})

test('expiry refreshes the directory and closes invite previews and spectator chat on another replica', { timeout: 30_000 }, async t => {
  const { left, right, db } = await accountNodes(t)
  const [host, viewer] = [await right.peer('host'), await right.peer('viewer')]
  const room: string = await host.send('room', { ...setup, private: true, spectators: true, publicSpectators: true })
  await viewer.send('inspect', { room, watch: true })
  const alias: string = viewer.lobby().rooms[0].id
  await viewer.send('followSpectators', { room: alias, watch: true })
  const removed = nextPush(host.ws, e => e.rooms?.length === 0 ? true : undefined)
  const preview = nextPush(viewer.ws, e => e.roomPreview?.id === room && !e.roomPreview.value ? true : undefined)
  const closed = nextPush(viewer.ws, e => e.spectatorRoom?.id === alias && e.spectatorRoom.closed ? true : undefined)
  const store = matchStore(db)
  const legacy = await store.get('rooms', room)
  delete legacy.lastActiveAt
  await store.saveRoom(legacy)
  await sweepWaitingRooms(db, Date.now() - day)
  await left.restart()
  await Promise.all([removed, preview, closed])
  await assert.rejects(viewer.send('join', { room, side: 'runner' }), /unavailable/)
})
