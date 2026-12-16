import assert from 'node:assert/strict'
import test from 'node:test'
import type { RoomInfo, Snapshot, SpectatorRoom } from '../../protocol.ts'
import { appendChat } from '../../server/chat.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Room } from '../../server/model.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextPush, nextRevision, session, viewingClosed, type Peer } from './testServer.ts'

async function follow(peer: Peer, room: string) {
  const initial = nextPush(peer.ws, e => e.spectatorRoom?.id === room ? e.spectatorRoom : undefined)
  await peer.send('followSpectators', { room, watch: true })
  return initial
}
function line(peer: Peer, match: string, text: string) {
  return nextPush(peer.ws, ({ snapshot: s }) => s?.brief.id === match && s.chat?.at(-1)?.text === text ? s : undefined)
}
function waitingLine(peer: Peer, room: string, text: string) {
  return nextPush(peer.ws, e => e.rooms?.find(r => r.id === room && r.chat?.at(-1)?.text === text)?.chat?.at(-1))
}

test('a busy audience cannot prevent the players from chatting', () => {
  const table: Room = { id: 'room', private: false, spectators: true, format: 'starter', title: 'Open', seats: {} }
  const post = (owner: string) => appendChat(table, { owner, name: owner, ready: false }, undefined, 'Hello')
  for (let i = 0; i < 32; i++) post('fan' + i)
  assert.throws(() => post('newcomer'), /few seconds/)
  assert.equal(appendChat(table, { owner: 'host', name: 'Host', ready: false }, 'corp', 'Thanks'), 33)
  table.messages![0].at = 0
  assert.equal(post('newcomer'), 34)
})

test('public waiting chat requires a signed-in follower and limits duplicate and burst sends across replicas',
  { timeout: 30000 }, async t => {
    const { left, right, a } = await accountNodes(t)
    const guest = await left.browserGuest((await a('account')).guestCookie)
    const host = await left.peer('host')
    const viewer = await right.peer('viewer')
    const other = await left.peer('viewer')
    const room = await host.send('room', { format: 'starter', side: 'corp', private: false })
    for (const op of ['followSpectators', 'spectatorChat'])
      await assert.rejects(guest.send(op, { room, watch: true, text: 'Hello' }), /Sign in/)
    await assert.rejects(viewer.send('spectatorChat', { room, text: 'Hello' }))
    assert.deepEqual(await follow(viewer, room), { id: room, lines: [] })
    for (const text of [null, '  ', 'x'.repeat(501), 'bad\u202etext'])
      await assert.rejects(viewer.send('spectatorChat', { room, text }))
    const text = 'x'.repeat(500)
    const received = waitingLine(host, room, text)
    const body = { room, name: 'host', side: 'runner', text: ' ' + text + ' ', at: 1, mine: false }
    const n = await viewer.send('spectatorChat', body, 'once')
    const sent = await received
    assert.ok(sent.at > 1)
    assert.deepEqual(sent, { n, name: 'viewer', text, at: sent.at })
    assert.deepEqual((await follow(other, room)).lines, [{ ...sent, mine: true }])
    assert.equal(await other.send('spectatorChat', body, 'once'), n)
    await viewer.send('followSpectators', { room, watch: false })
    await assert.rejects(viewer.send('spectatorChat', { room, text: 'Unsubscribed' }))
    const seen: SpectatorRoom[] = []
    viewer.ws.on('message', data => {
      const { spectatorRoom } = JSON.parse(String(data))
      if (spectatorRoom) seen.push(spectatorRoom)
    })
    for (let i = 1; i < 6; i++) {
      const text = 'Message ' + i
      const pushed = waitingLine(host, room, text)
      const n = await other.send('spectatorChat', { room, text })
      assert.equal((await pushed).n, n)
    }
    await assert.rejects(other.send('spectatorChat', { room, text: 'Seventh' }))
    const listener = await right.peer('listener')
    assert.equal((await follow(listener, room)).lines.length, 6)
    const closed = nextPush(listener.ws, e => e.spectatorRoom?.closed ? e.spectatorRoom : undefined)
    await host.send('leave', { room })
    assert.deepEqual(await closed, { id: room, lines: [], closed: true })
    assert.deepEqual(seen, [])
  })

test('invite-only spectator chat follows the invitation into play and starts fresh on a rematch',
  { timeout: 30000 }, async t => {
    const { peer } = await localServer(t)
    const host = await peer('host'), runner = await peer('opponent'), viewer = await peer('viewer')
    const setup = { format: 'starter', private: true, side: 'corp' }
    const disabled = await host.send('room', setup)
    assert.deepEqual(await follow(viewer, disabled), { id: disabled, lines: [], closed: true })
    assert.deepEqual(await follow(viewer, 'bad:address'), { id: 'bad:address', lines: [], closed: true })
    await host.send('leave', { room: disabled })
    const room = await host.send('room', { ...setup, spectators: true })
    await runner.send('join', { room, side: 'runner' })
    await viewer.send('followLobby', { watch: true })
    const opaque = viewer.lobby().rooms[0].id
    assert.deepEqual(await follow(viewer, opaque), { id: opaque, lines: [], closed: true })
    await assert.rejects(viewer.send('spectatorChat', { room: opaque, text: 'Outside' }))
    const bystander = await peer('bystander')
    const leaked: SpectatorRoom[] = []
    bystander.ws.on('message', data => {
      const { spectatorRoom } = JSON.parse(String(data))
      if (spectatorRoom) leaked.push(spectatorRoom)
    })
    await follow(viewer, room)
    const n = await viewer.send('spectatorChat', { room, text: 'Good luck' })
    const handoff = nextPush(viewer.ws, e => e.spectatorRoom?.match ? e.spectatorRoom : undefined)
    for (const p of [host, runner]) await p.send('ready', { room, ready: true, spectators: true })
    const { match } = await host.send('inspect', { room })
    const { watch, move, stamp } = session(match)
    const seat = await watch(host)
    assert.ok(seat.watchKey)
    const notice = await handoff
    assert.equal(notice.id, room)
    assert.equal(notice.match, match)
    assert.equal(notice.watchKey, seat.watchKey)
    assert.deepEqual(await follow(viewer, room), { id: room, lines: [], match, watchKey: seat.watchKey })
    await assert.rejects(viewer.send('spectatorChat', { room, text: 'Still waiting?' }))
    await assert.rejects(viewer.send('spectatorChat', { match, text: 'No active watch' }))
    const board = await viewer.send('spectate', { match, watchKey: notice.watchKey })
    assert.equal(board.chat[0].n, n)
    assert.equal(board.chat[0].mine, true)
    assert.equal(board.chat[0].text, 'Good luck')
    await viewer.send('unfollow', { match })
    await assert.rejects(viewer.send('spectatorChat', { match, text: 'Not watching' }))
    await move(host, 'concede')
    assert.ok(!JSON.stringify(await host.send('replay', { match, perspective: 'corp' })).includes('Good luck'))
    for (const p of [host, runner]) await p.send('rematch', stamp(await watch(p)))
    await assert.rejects(host.send('chat', { match, text: 'Old deal' }))
    assert.deepEqual((await follow(viewer, room)).lines, [])
    await bystander.send('followLobby', { watch: true })
    assert.deepEqual(leaked, [])
    assert.ok(!JSON.stringify(bystander.lobby()).includes(seat.watchKey))
  })

for (const privateSeats of [false, true]) {
  test(`a watch invitation stays separate from ${privateSeats ? 'invite-only' : 'public'} seats through the deal`,
    { timeout: 30000 }, async t => {
      const { peer, db } = await localServer(t)
      const host = await peer('host'), runner = await peer('runner'), viewer = await peer('viewer')
      const room = await host.send('room', {
        format: 'starter', side: 'corp', private: privateSeats, spectators: 'link', fullInfo: true,
      })
      // Briefly occupying an open seat must not grant lasting access.
      await runner.send('join', { room, side: 'runner' })
      const old = (await runner.send('inspect', { room })).watchInvite
      assert.ok(old)
      await runner.send('leave', { room })
      await assert.rejects(runner.send('inspect', { room: old }))
      const { watchInvite } = await host.send('inspect', { room })
      assert.ok(watchInvite && watchInvite !== room)
      const listing: RoomInfo = viewer.lobby().rooms[0]
      assert.equal(listing.private, privateSeats)
      assert.equal(listing.viewing, 'invite')
      assert.equal(listing.id === room, !privateSeats)
      const join = await runner.send('inspect', { room })
      for (const info of [listing, join]) {
        assert(!info.spectators)
        assert(!JSON.stringify(info).includes(watchInvite))
      }
      assert.equal((await follow(runner, room)).closed, true)
      await assert.rejects(runner.send('spectatorChat', { room, text: 'No invitation' }))
      await assert.rejects(viewer.send('join', { room: watchInvite, side: 'runner' }))
      const preview = await viewer.send('inspect', { room: watchInvite, watch: true })
      assert.equal(preview.watchOnly, true)
      assert(!JSON.stringify(preview).includes(room))
      await follow(viewer, watchInvite)
      await viewer.send('spectatorChat', { room: watchInvite, text: 'Good luck' })
      const updated = nextPush(viewer.ws, e => e.roomPreview?.value?.status === 'preparing' ? e.roomPreview.value : undefined)
      await runner.send('join', { room, side: 'runner' })
      assert(!JSON.stringify(await updated).includes(room))

      // Older servers accept the seat link when spectators is true and
      // record "full" consent without showing the separate watch invitation.
      const store = matchStore(db)
      const waiting = await store.get('rooms', room)
      assert(!waiting.spectators)
      Object.assign(waiting.seats.corp!, { ready: true, viewingConsent: 'full' })
      await store.saveRoom(waiting)
      await assert.rejects(runner.send('ready', { room, ready: true, fullInfo: true }), /spectator/i)
      const ready = { room, ready: true, spectators: true, fullInfo: true }
      await assert.rejects(runner.send('ready', ready), /opponent must review/)
      const handoff = nextPush(viewer.ws, e => e.spectatorRoom?.match ? e.spectatorRoom : undefined)
      for (const p of [host, runner]) await p.send('ready', ready)
      const { match, watchKey } = await handoff
      assert.ok(match && watchKey && watchKey !== watchInvite)
      // Legacy replicas also authorize anyone to watch a listed match.
      assert(!(await store.get('matches', match)).listed)
      const seat = await session(match).watch(host)
      assert.equal(seat.private, privateSeats)
      assert.equal(seat.watchKey, watchKey)
      assert.equal(seat.viewing, 'invite')
      const invite = await viewer.send('inspect', { room: watchInvite })
      assert.equal(invite.watchKey, watchKey)
      assert.ok(seat.fullKey && !JSON.stringify(invite).includes(seat.fullKey))
      assert(!JSON.stringify(viewer.lobby()).includes(watchKey))
      assert.equal(viewer.lobby().rooms[0].match, undefined)
      await assert.rejects(viewer.send('inspect', { room }))
      assert.equal((await follow(viewer, room)).closed, true)
      await assert.rejects(viewer.send('spectate', { match }))
      await assert.rejects(viewer.send('spectate', { match, watchKey, perspective: 'omni' }))
      const board = await viewer.send('spectate', { match, watchKey })
      assert.equal(board.perspective, 'public')
      assert.equal(board.chat[0].text, 'Good luck')
      const revoked = viewingClosed(viewer, match)
      await runner.send('closeViewing', { match, scope: 'all' })
      await revoked
      await assert.rejects(viewer.send('inspect', { room: watchInvite }))
      await assert.rejects(viewer.send('spectate', { match, watchKey }))
    })
}

test('a public seat never opens a closed spectator feed, including on rematch', async t => {
  const { peer } = await localServer(t)
  const host = await peer('host'), runner = await peer('runner'), viewer = await peer('viewer')
  const room = await host.send('room', { format: 'starter', side: 'corp', private: false, spectators: 'off' })
  await runner.send('followLobby', { watch: true })
  const listing: RoomInfo = runner.lobby().rooms[0]
  assert.equal(listing.viewing, 'off')
  await runner.send('join', { room: listing.id, side: 'runner' })
  assert.equal((await follow(viewer, room)).closed, true)
  for (const p of [host, runner]) await p.send('ready', { room, ready: true })
  const { match } = await host.send('inspect', { room })
  assert.equal(viewer.lobby().rooms[0].match, undefined)
  await assert.rejects(viewer.send('inspect', { room }))
  await assert.rejects(viewer.send('spectate', { match }))
  const { move, watch, stamp } = session(match)
  await move(host, 'concede')
  for (const p of [host, runner]) await p.send('rematch', stamp(await watch(p)))
  assert.equal((await host.send('inspect', { room })).viewing, 'off')
  assert.equal((await follow(viewer, room)).closed, true)
})

test('a private listing grants shared chat without the invitation, with live updates and immediate revocation',
  { timeout: 30000 }, async t => {
    const { left, right } = await accountNodes(t)
    const host = await left.peer('host'), runner = await left.peer('opponent')
    const policy = { private: true, spectators: true, publicSpectators: true, fullInfo: true }
    const room = await host.send('room', { ...policy, side: 'corp', format: 'starter' })
    const viewer = await right.peer('viewer'), coach = await right.peer('coach')
    await viewer.send('followLobby', { watch: true })
    const id = viewer.lobby().rooms[0].id
    assert.notEqual(id, room)
    assert.deepEqual(await follow(viewer, id), { id, lines: [] })
    const beforeJoin = await host.send('inspect', { room })
    assert.ok(beforeJoin.chatId)
    assert.equal(beforeJoin.allowSpectatorChat, true)
    const toSeat = waitingLine(host, room, 'Hello')
    await viewer.send('spectatorChat', { room: id, text: 'Hello' })
    assert.equal((await toSeat).name, 'viewer')
    const toViewer = nextPush(viewer.ws, e => e.spectatorRoom?.lines.find(l => l.text === 'Welcome'))
    await host.send('roomChat', { room, chatId: beforeJoin.chatId, text: 'Welcome' })
    assert.equal((await toViewer).side, 'corp')
    await runner.send('join', { room, side: 'runner' })
    const { chatId, chat } = await runner.send('inspect', { room })
    assert.equal(chatId, beforeJoin.chatId)
    assert.deepEqual(chat.map((l: { text: string }) => l.text), ['Hello', 'Welcome'])
    const both = [host, runner].map(p => waitingLine(p, room, 'Good luck'))
    await viewer.send('spectatorChat', { room: id, text: 'Good luck' })
    await Promise.all(both)
    const handoff = nextPush(viewer.ws, e => e.spectatorRoom?.match ? e.spectatorRoom : undefined)
    for (const p of [host, runner]) await p.send('ready', { room, ready: true, ...policy })
    const notice = await handoff
    assert.equal(notice.id, id)
    assert.ok(notice.match)
    assert.equal(notice.publicFullInfo, undefined)
    const match = notice.match
    const { watch } = session(match)
    const seat = await watch(host)
    assert.ok(seat.fullKey)
    const board: Snapshot = await viewer.send('spectate', { match })
    const full = await coach.send('spectate', { match, perspective: 'omni', fullKey: seat.fullKey })
    for (const value of [notice, board, full, viewer.lobby()])
      for (const secret of [room, seat.fullKey, chatId, beforeJoin.chatId]) assert.ok(!JSON.stringify(value).includes(secret))
    assert.equal(notice.watchKey, undefined)
    assert.equal(board.allowSpectatorChat, true)
    for (const snap of [board, full, seat] as Snapshot[])
      assert.deepEqual(snap.chat?.map(l => l.text), ['Hello', 'Welcome', 'Good luck'])
    const onBoard = line(viewer, match, 'Dealt')
    await host.send('chat', { match, text: 'Dealt', side: 'runner' })
    const update = await onBoard
    assert.equal(update.brief.revision, board.brief.revision)
    assert.equal(update.chat?.at(-1)?.side, 'corp')
    assert.equal(update.chat?.at(-1)?.name, 'host')
    const second = await right.peer('another')
    await second.send('spectate', { match })
    const echo = line(viewer, match, 'Watching'), audience = line(second, match, 'Watching')
    await viewer.send('spectatorChat', { match, text: 'Watching' })
    assert.equal((await echo).chat?.at(-1)?.mine, true)
    assert.equal((await audience).chat?.at(-1)?.mine, undefined)
    assert.equal((await watch(host)).chat?.at(-1)?.text, 'Watching')
    const atTable = line(host, match, 'Thanks')
    await coach.send('spectatorChat', { match, text: 'Thanks' })
    assert.equal((await atTable).brief.revision, board.brief.revision)
    const revoked = viewingClosed(coach, match)
    await runner.send('closeViewing', { match, scope: 'full' })
    await revoked
    await assert.rejects(coach.send('spectatorChat', { match, text: 'Revoked' }))
    await viewer.send('spectatorChat', { match, text: 'Still here' })
    const closed = viewingClosed(viewer, match)
    await host.send('closeViewing', { match, scope: 'all' })
    await closed
    await assert.rejects(viewer.send('spectatorChat', { match, text: 'Closed' }))
    const after = await watch(host)
    assert.equal(after.allowSpectatorChat, false)
    assert.equal(after.chat?.at(-1)?.text, 'Still here')
    await host.send('chat', { match, text: 'Now just us' })
    assert.equal((await watch(runner)).chat?.at(-1)?.text, 'Now just us')
  })

test('disabling in-game spectator chat keeps the waiting room shared and excludes even full-info viewers after the deal',
  { timeout: 30000 }, async t => {
    const { peer } = await localServer(t)
    const host = await peer('host'), runner = await peer('runner'), viewer = await peer('viewer')
    const policy = { private: false, spectators: true, fullInfo: true, publicFullInfo: true, allowSpectatorChat: false }
    const room = await host.send('room', { ...policy, side: 'corp', format: 'starter' })
    await runner.send('join', { room, side: 'runner' })
    const waiting: RoomInfo = await host.send('inspect', { room })
    assert.equal(waiting.allowSpectatorChat, false)
    assert.equal(waiting.publicFullInfo, true)
    await assert.rejects(host.send('ready', { room, ready: true, ...policy, publicFullInfo: false }), /public full-information/)
    assert.deepEqual(await follow(viewer, room), { id: room, lines: [] })
    const message = waitingLine(runner, room, 'See you at the table')
    await viewer.send('spectatorChat', { room, text: 'See you at the table' })
    await message
    const handoff = nextPush(viewer.ws, e => e.spectatorRoom?.match ? e.spectatorRoom : undefined)
    for (let deal = 0; deal < 2; deal++) {
      for (const p of [host, runner]) await p.send('ready', { room, ready: true, ...policy })
      const { match } = await host.send('inspect', { room })
      const { watch, move, stamp } = session(match)
      const seat = await watch(host)
      assert.equal(seat.allowSpectatorChat, false)
      assert.equal(seat.publicFullInfo, true)
      if (!deal) {
        assert.deepEqual(await handoff, { id: room, lines: [], match, publicFullInfo: true })
        assert.equal(seat.chat?.[0].text, 'See you at the table')
      } else assert.equal(seat.chat?.length ?? 0, 0)
      await runner.send('chat', { match, text: 'Players only' })
      assert.equal((await watch(host)).chat?.at(-1)?.text, 'Players only')
      for (const perspective of ['public', 'omni']) {
        const snap = await viewer.send('spectate', { match, perspective })
        assert.equal(snap.publicFullInfo, true)
        assert.equal(snap.perspective, perspective)
        assert.equal(snap.allowSpectatorChat, false)
        assert.equal(snap.chat, undefined)
        await assert.rejects(viewer.send('spectatorChat', { match, text: 'Not allowed' }))
      }
      const update = nextRevision(viewer.ws, match, 1)
      await move(host, 'concede')
      assert.equal((await update).chat, undefined)
      if (!deal) {
        for (const p of [host, runner]) await p.send('rematch', stamp(await watch(p)))
        assert.equal((await host.send('inspect', { room })).allowSpectatorChat, false)
      }
    }
  })
