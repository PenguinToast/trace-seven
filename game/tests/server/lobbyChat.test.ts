import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import type { RawData } from 'ws'
import type { LobbyChatLine, RoomInfo } from '../../protocol.ts'
import { sweepTransient } from '../../server/receipts.ts'
import { accountNodes } from './publicServer.ts'
import { session, type Peer } from './testServer.ts'

// Wait for a push to a different replica, without fetching a fresh copy.
function delivered(player: Peer, match: (event: { lobbyChat?: LobbyChatLine[]; rooms?: RoomInfo[] }) => boolean) {
  return new Promise<void>(resolve => {
    function receive(data: RawData) {
      if (!match(JSON.parse(data.toString()))) return
      player.ws.off('message', receive)
      resolve()
    }
    player.ws.on('message', receive)
  })
}

test('lobby chat is signed-in, scoped to the directory, bounded and idempotent across replicas', { timeout: 30000 }, async t => {
  const { left, right, a, db } = await accountNodes(t)
  const guest = await left.browserGuest((await a('account')).guestCookie)
  const sender = await left.peer('pilot')
  const listener = await right.peer('navigator')
  for (const op of ['followLobby', 'lobbyChat', 'roomChat'])
    await assert.rejects(guest.send(op, { watch: true, text: 'hi' }), /Sign in/)
  await assert.rejects(sender.send('lobbyChat', { text: 'hi' }), /Open Multiplayer/)
  for (const player of [sender, listener]) {
    await player.send('followLobby', { watch: true })
    assert.deepEqual(player.lobby().chat, [])
  }
  for (const text of ['  ', 'a'.repeat(501), 'trick\u202etext'])
    await assert.rejects(sender.send('lobbyChat', { text }), /Enter a message/)
  const first = delivered(listener, e => e.lobbyChat?.[0]?.text === 'Hello!')
  const body = { name: 'impostor', text: ' Hello! ', at: 1, mine: false }
  const n = await sender.send('lobbyChat', body, 'once')
  await first
  const line = sender.lobby().chat[0]
  assert.ok(line.at > 1)
  assert.deepEqual(line, { n, name: 'pilot', mine: true, text: 'Hello!', at: line.at })
  assert.deepEqual(listener.lobby().chat, [{ n, name: 'pilot', text: 'Hello!', at: line.at }])
  const otherTab = await right.peer('pilot')
  await otherTab.send('followLobby', { watch: true })
  assert.deepEqual(otherTab.lobby().chat, [line])
  assert.equal(await otherTab.send('lobbyChat', body, 'once'), n)
  await listener.send('followLobby', { watch: false })
  for (let i = 0; i < 5; i++) await sender.send('lobbyChat', { text: 'Message ' + i })
  await assert.rejects(otherTab.send('lobbyChat', { text: 'One too many' }), /few seconds/)
  assert.deepEqual(listener.lobby().chat, [{ n, name: 'pilot', text: 'Hello!', at: line.at }])
  assert.equal(guest.lobby().chat, undefined)

  await db.query(`INSERT INTO lobby_messages (owner,text,created_at)
    SELECT owner, 'Older', now() - interval '10 minutes'
    FROM lobby_messages CROSS JOIN generate_series(1,6)`)
  await listener.send('followLobby', { watch: true })
  assert.equal(listener.lobby().chat.length, 32)
  await listener.send('lobbyChat', { text: 'Latest' })
  assert.equal(listener.lobby().chat.length, 32)
  assert.equal(listener.lobby().chat.at(-1).text, 'Latest')
  assert.equal((await db.query('SELECT n FROM lobby_messages')).rowCount, 32)
  await db.query("UPDATE lobby_messages SET created_at=now() - interval '25 hours'")
  await listener.send('followLobby', { watch: true })
  assert.deepEqual(listener.lobby().chat, [])
  await sweepTransient(db)
  assert.equal((await db.query('SELECT n FROM lobby_messages')).rowCount, 0)
})

test('room presence follows the last open tab across replicas and ignores unrelated sessions', { timeout: 10000 }, async t => {
  const { left, right } = await accountNodes(t)
  const host = await left.peer('host')
  const runner = await right.peer('runner')
  const room = await host.send('room', { format: 'starter', side: 'corp', private: true })
  const presence = (online: boolean) => delivered(host, e =>
    !!e.rooms?.some(r => r.id === room && r.seats.runner?.online === online))
  const joined = presence(true)
  await runner.send('join', { room, side: 'runner' })
  await joined

  const updates: boolean[] = []
  host.ws.on('message', data => {
    const { rooms } = JSON.parse(data.toString())
    if (rooms) updates.push(rooms[0]?.seats.runner?.online)
  })
  const bystander = await left.peer('bystander')
  await bystander.send('followLobby', { watch: true })
  const second = await left.peer('runner')
  await second.send('inspect', { room })
  assert.deepEqual(bystander.lobby().rooms[0].seats, {})
  const leaving = once(second.ws, 'close')
  second.ws.close()
  await leaving
  const offline = presence(false)
  runner.ws.close()
  await offline
  const back = presence(true)
  await right.peer('runner')
  await back
  assert.deepEqual(updates, [false, true])
})

test('changing opponents clears the conversation and invalidates old room messages', { timeout: 30000 }, async t => {
  const { left, right } = await accountNodes(t)
  const corp = await left.peer('corp')
  const runner = await right.peer('runner')
  const viewer = await right.peer('viewer')
  const policy = { private: false, spectators: true, fullInfo: true }
  const room = await corp.send('room', { ...policy, side: 'corp', format: 'starter' })
  const inspect = (p: Peer): Promise<RoomInfo> => p.send('inspect', { room })
  const initial = (await inspect(corp)).chatId
  assert.ok(initial)
  await runner.send('join', { room, side: 'runner' })
  const { chatId } = await inspect(corp)
  assert.equal(chatId, initial)
  const note = { room, chatId, text: 'Remember to ready up', side: 'runner' }
  await assert.rejects(viewer.send('roomChat', note))
  const notice = delivered(runner, e => !!e.rooms?.some(r => r.id === room && r.chat?.length === 1))
  await corp.send('roomChat', note)
  await notice
  const listed = (p: Peer): RoomInfo => p.lobby().rooms.find((r: RoomInfo) => r.id === room)
  const sent = listed(runner).chat!
  assert.deepEqual(sent, [{ side: 'corp', text: note.text, n: 1, name: 'corp', at: sent[0].at }])
  for (const info of [await inspect(viewer), listed(viewer)]) {
    assert.equal(info.chatId, undefined)
    assert.equal(info.chat, undefined)
  }
  await runner.send('leave', { room })
  const waiting = await inspect(corp)
  assert.deepEqual(waiting.chat, [])
  assert.notEqual(waiting.chatId, initial)
  await viewer.send('join', { room, side: 'runner' })
  const replacement = await inspect(viewer)
  assert.deepEqual(replacement.chat, [])
  assert.notEqual(replacement.chatId, chatId)
  await assert.rejects(corp.send('roomChat', note), /seats changed/)
  const greeting = { room, chatId: replacement.chatId, text: 'Good luck!' }
  await viewer.send('roomChat', greeting)
  for (const p of [corp, viewer]) await p.send('ready', { room, ready: true, ...policy })
  const active = await inspect(corp)
  assert.ok(active.match)
  assert.equal(active.chat, undefined)
  assert.equal(active.chatId, replacement.chatId)
  assert.equal((await inspect(viewer)).chatId, replacement.chatId)
  assert.equal((await inspect(runner)).chatId, undefined)
  const match = active.match
  const { watch, move, stamp } = session(match)
  const start = (await watch(corp)).chat!
  assert.deepEqual(start, [{ n: 1, side: 'runner', text: 'Good luck!', name: 'viewer', at: start[0].at }])
  assert.equal(await corp.send('chat', { match, text: 'Thanks!' }), 2)
  const spectator = await runner.send('spectate', { match, perspective: 'omni', fullKey: (await watch(viewer)).fullKey })
  assert.deepEqual(spectator.chat.map((line: { text: string }) => line.text), ['Good luck!', 'Thanks!'])
  await move(corp, 'concede')
  for (const p of [corp, viewer]) await p.send('rematch', stamp(await watch(p)))
  const fresh = await inspect(corp)
  assert.notEqual(fresh.chatId, replacement.chatId)
  assert.deepEqual(fresh.chat, [])
  await assert.rejects(viewer.send('roomChat', greeting), /seats changed/)
})
