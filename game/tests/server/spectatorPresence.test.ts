import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import type { ChatEvent, RoomInfo, Snapshot, SpectatorRoom } from '../../protocol.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, session, type Peer } from './testServer.ts'

// Observe actual lobby and board pushes. A fresh inspect or watch could mask
// a dropped update on the other replica.
function observe(peer: Peer) {
  const events: ChatEvent[] = [], feeds: SpectatorRoom[] = [], closed: string[] = []
  const boards: Snapshot[] = []
  peer.ws.on('message', data => {
    const { spectatorEvent, spectatorRoom, viewingClosed, snapshot } = JSON.parse(data.toString())
    if (spectatorEvent) events.push(spectatorEvent)
    if (spectatorRoom) feeds.push(spectatorRoom)
    if (viewingClosed) closed.push(viewingClosed)
    if (snapshot) boards.push(snapshot)
  })
  async function until(condition: () => boolean) {
    const signal = AbortSignal.timeout(8000)
    while (!condition()) await once(peer.ws, 'message', { signal })
  }
  const listing = (): RoomInfo | undefined => peer.lobby()?.rooms[0]
  async function count(n: number, live = false) {
    await until(() => !!listing() && (listing()!.status === 'playing') === live && (listing()!.spectatorCount ?? 0) === n)
    return listing()!
  }
  const follow = (room: string, watch = true) => peer.send('followSpectators', { room, watch })
  return { peer, events, feeds, closed, boards, until, listing, count, follow }
}

type Client = ReturnType<typeof observe>
async function roster(players: Client[], outsider: Client, names: string[], live = false) {
  for (const p of players) {
    const room = await p.count(names.length, live)
    assert.deepEqual(room.spectatorNames?.toSorted() ?? [], names.toSorted())
  }
  const listed = await outsider.count(names.length, live)
  assert.equal(listed.spectatorNames, undefined)
  for (const name of names) assert.ok(!JSON.stringify(listed).includes(JSON.stringify(name)))
}

test('waiting and live public counts follow distinct accounts across tabs, seat changes and the deal',
  { timeout: 30000 }, async t => {
    const { left, right } = await accountNodes(t)
    const corp = observe(await left.peer('Host')), runner = observe(await right.peer('Player'))
    const viewer = observe(await right.peer('Watcher')), duplicate = observe(await left.peer('Watcher'))
    const outside = observe(await right.peer('Bystander'))
    const room = await corp.peer.send('room', { format: 'starter', side: 'corp', private: false })
    await roster([corp], outside, [])
    await viewer.follow(room)
    await roster([corp], outside, ['Watcher'])
    await duplicate.follow(room)
    await viewer.follow(room, false)
    await runner.follow(room)
    await roster([corp], outside, ['Player', 'Watcher'])
    assert.equal((await outside.peer.send('inspect', { room })).spectatorNames, undefined)
    await runner.peer.send('join', { room, side: 'runner' })
    await roster([corp, runner], outside, ['Watcher'])
    await duplicate.until(() => duplicate.events.some(e => e.side === 'runner' && e.joined))
    assert.equal(duplicate.events.find(e => e.side === 'runner')?.name, 'Player')
    await runner.peer.send('leave', { room })
    await duplicate.until(() => duplicate.events.some(e => e.side === 'runner' && !e.joined))
    assert.deepEqual(duplicate.events.filter(e => e.name === 'Player').map(e => [e.side, e.joined]),
      [[undefined, true], ['runner', true], ['runner', false]])
    await runner.peer.send('join', { room, side: 'runner' })
    await duplicate.follow(room, false)
    await roster([corp, runner], outside, [])
    await viewer.follow(room)
    await roster([corp, runner], outside, ['Watcher'])
    for (const player of [corp, runner]) await player.peer.send('ready', { room, ready: true, spectators: true })
    await viewer.until(() => !!viewer.feeds.at(-1)?.match)
    const match = viewer.feeds.at(-1)!.match!
    await roster([corp, runner], outside, [], true)
    const board: Snapshot = await viewer.peer.send('spectate', { match })
    assert.equal(board.spectatorNames, undefined)
    await roster([corp, runner], outside, ['Watcher'], true)
    const guest = await left.peer('Friend')
    const otherBoard: Snapshot = await guest.send('spectate', { match })
    assert.equal(otherBoard.spectatorNames, undefined)
    await roster([corp, runner], outside, ['Friend', 'Watcher'], true)
    await guest.send('unfollow', { match })
    await viewer.until(() => viewer.events.some(e => e.match === match && !e.joined))
    assert.deepEqual(viewer.events.filter(e => e.match === match).map(e => [e.name, e.joined]),
      [['Friend', true], ['Friend', false]])
    await viewer.peer.send('unfollow', { match })
    await roster([corp, runner], outside, [], true)
    const departures = () => corp.events.filter(e => e.match === match && e.name === 'Watcher' && !e.joined).length
    await corp.until(() => departures() === 1)
    await viewer.peer.send('spectate', { match })
    await roster([corp, runner], outside, ['Watcher'], true)
    viewer.peer.ws.close()
    await roster([corp, runner], outside, [], true)
    await corp.until(() => departures() === 2)
    const changes = corp.events.filter(e => e.name === 'Watcher')
    assert.deepEqual(changes.map(e => [e.room, e.match, e.joined]), [
      [room, undefined, true], [room, undefined, false], [room, undefined, true],
      [undefined, match, true], [undefined, match, false], [undefined, match, true], [undefined, match, false],
    ])
    assert.ok(changes.every(e => e.at > 0 && !e.side))
    assert.deepEqual(outside.events, [])
  })

for (const duplicate of [false, true]) test(
  'a delayed replica handles a spectator taking and leaving a seat ' + (duplicate ? 'with a second tab' : 'from one tab'),
  { timeout: 30000 }, async t => {
    const { db, left, right } = await accountNodes(t)
    const host = observe(await left.peer('Host')), player = observe(await right.peer('Player'))
    const room = await host.peer.send('room', { format: 'starter', side: 'corp', private: false })
    await player.follow(room)
    await host.until(() => host.events.some(e => e.name === 'Player' && e.joined))
    const tab = duplicate ? observe(await left.peer('Player')) : undefined
    await tab?.follow(room)

    // Hold the host's command queue before it locks the room. Both seat
    // changes must commit before this replica can process either notice.
    await db.query('BEGIN')
    let ready: Promise<unknown>
    try {
      await db.query(`SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':receipts:' || owner, 0))
        FROM accounts WHERE username='Host'`)
      ready = host.peer.send('ready', { room, ready: true, spectators: true })
      const until = Date.now() + 5000
      while (!(await db.query(`SELECT 1 FROM pg_locks WHERE NOT granted
        AND pg_backend_pid() = ANY(pg_blocking_pids(pid))`)).rowCount) {
        assert.ok(Date.now() < until, 'Host did not reach the receipt lock')
        await delay(10)
      }
      await player.peer.send('join', { room, side: 'runner' })
      await player.peer.send('leave', { room })
    } finally {
      await db.query('ROLLBACK')
    }
    await ready
    await host.until(() => host.events.some(e => e.side === 'runner' && !e.joined))
    if (tab) await tab.until(() => !!tab.feeds.at(-1)?.closed)
    await host.count(0)

    // Only the seat transition is silent. A later visit by the same
    // account must still announce an ordinary arrival and departure.
    await player.follow(room)
    await host.count(1)
    await player.follow(room, false)
    await host.count(0)
    await host.until(() => host.events.at(-1)?.side === undefined && host.events.at(-1)?.joined === false)
    assert.deepEqual(host.events.filter(e => e.name === 'Player').map(e => [e.side, e.joined]),
      [[undefined, true], ['runner', true], ['runner', false], [undefined, true], [undefined, false]])
  })

test('private lobby counts reveal no names or invite, even when the same watcher uses both addresses',
  { timeout: 30000 }, async t => {
    const { peer } = await localServer(t)
    const host = observe(await peer('Host')), observer = observe(await peer('Visitor'))
    const watcher = observe(await peer('Pilot')), duplicate = observe(await peer('Pilot'))
    const other = observe(await peer('Fan'))
    const room = await host.peer.send('room', {
      side: 'corp', format: 'starter', private: true, spectators: true, publicSpectators: true,
    })
    const id = (await observer.count(0)).id
    assert.notEqual(id, room)
    await watcher.follow(id)
    await duplicate.follow(room)
    await roster([host], observer, ['Pilot'])
    await other.follow(id)
    await roster([host], observer, ['Fan', 'Pilot'])
    await watcher.until(() => watcher.events.some(e => e.name === 'Fan' && e.joined))
    const gone = once(duplicate.peer.ws, 'close')
    duplicate.peer.ws.close()
    await gone
    await other.follow(id, false)
    await roster([host], observer, ['Pilot'])
    await watcher.until(() => watcher.events.some(e => e.name === 'Fan' && !e.joined))
    assert.deepEqual(watcher.events.map(e => [e.room, e.name, e.joined]), [[id, 'Fan', true], [id, 'Fan', false]])
    assert.ok(!JSON.stringify([watcher.feeds, watcher.events, observer.listing()]).includes(room))
    watcher.peer.ws.close()
    await roster([host], observer, [])
    await host.until(() => host.events.some(e => !e.joined && e.name === 'Pilot'))
    assert.deepEqual(host.events.filter(e => e.name === 'Pilot').map(e => e.joined), [true, false])
    assert.deepEqual(observer.events, [])
  })

test('only seats see the private live roster with chat off, including full-info viewers and revocations',
  { timeout: 30000 }, async t => {
    const { left, right } = await accountNodes(t)
    const corp = observe(await left.peer('North')), runner = observe(await right.peer('South'))
    const outside = observe(await left.peer('Outside'))
    const viewer = observe(await right.peer('Audience')), duplicate = observe(await left.peer('Audience'))
    const coach = observe(await right.peer('Coach'))
    const policy = { private: true, spectators: true, allowSpectatorChat: false, fullInfo: true }
    const room = await corp.peer.send('room', { ...policy, side: 'corp', format: 'starter' })
    await runner.peer.send('join', { room, side: 'runner' })
    await viewer.follow(room)
    await roster([corp, runner], outside, ['Audience'])
    for (const player of [corp, runner]) await player.peer.send('ready', { room, ready: true, ...policy })
    await viewer.until(() => !!viewer.feeds.at(-1)?.match)
    const { match, watchKey } = viewer.feeds.at(-1)!
    assert.ok(match && watchKey)
    await roster([corp, runner], outside, [], true)
    const { watch, move } = session(match)
    const fullKey = (await watch(corp.peer)).fullKey
    assert.ok(fullKey)
    await assert.rejects(outside.peer.send('spectate', { match }))
    await viewer.peer.send('spectate', { match, watchKey })
    await roster([corp, runner], outside, ['Audience'], true)
    for (const perspective of ['omni', 'corp', 'runner']) {
      const board = await duplicate.peer.send('spectate', { match, perspective, fullKey })
      assert.equal(board.spectatorNames, undefined)
    }
    const full = await coach.peer.send('spectate', { match, perspective: 'omni', fullKey })
    assert.equal(full.spectatorNames, undefined)
    await roster([corp, runner], outside, ['Audience', 'Coach'], true)
    assert.equal(outside.listing()?.match, undefined)
    assert.equal((await outside.peer.send('inspect', { room })).spectatorNames, undefined)
    assert.deepEqual((await watch(corp.peer)).spectatorNames?.toSorted(), ['Audience', 'Coach'])
    await move(corp.peer, 'keep')
    for (const p of [corp, runner, viewer, coach]) {
      await p.until(() => p.boards.at(-1)?.brief.revision === 1)
      const snap = p.boards.at(-1)!
      if (snap.spectator) {
        assert.equal(snap.spectatorNames, undefined)
        assert.equal(snap.chat, undefined)
      } else assert.deepEqual(snap.spectatorNames?.toSorted(), ['Audience', 'Coach'])
    }
    await corp.peer.send('closeViewing', { match, scope: 'full' })
    for (const p of [duplicate, coach]) await p.until(() => p.closed.includes(match))
    await roster([corp, runner], outside, ['Audience'], true)
    await runner.peer.send('closeViewing', { match, scope: 'all' })
    await viewer.until(() => viewer.closed.includes(match))
    await roster([corp, runner], outside, [], true)
    for (const seat of [corp, runner]) {
      await seat.until(() => seat.events.some(e => e.match === match && !e.joined && e.name === 'Audience'))
      assert.deepEqual(seat.events.filter(e => e.match === match).map(e => [e.name, e.joined]), [
        ['Audience', true], ['Coach', true], ['Coach', false], ['Audience', false],
      ])
      assert.deepEqual((await watch(seat.peer)).spectatorNames ?? [], [])
    }
    for (const p of [viewer, duplicate, coach, outside]) assert.ok(!p.events.some(e => e.match === match))
  })
