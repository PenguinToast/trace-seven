import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import type { ChatEvent, Snapshot } from '../../protocol.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, session, type Peer } from './testServer.ts'

// Observe unsolicited pushes separately from command replies. The admin's
// replica has neither seat, so a fresh request could mask a missed fanout.
function observe(peer: Peer) {
  const boards: Snapshot[] = [], ordinary: Snapshot[] = [], events: ChatEvent[] = []
  let demoted = false
  peer.ws.on('message', data => {
    const msg = JSON.parse(data.toString())
    if (msg.adminBoard) boards.push(msg.adminBoard)
    if (msg.snapshot) ordinary.push(msg.snapshot)
    if (msg.spectatorEvent) events.push(msg.spectatorEvent)
    if (!msg.hello && msg.role === 'player') demoted = true
  })
  async function until(condition: () => boolean) {
    const signal = AbortSignal.timeout(8000)
    while (!condition()) await once(peer.ws, 'message', { signal })
  }
  return { boards, ordinary, events, until, demoted: () => demoted }
}

async function deal(corp: Peer, runner: Peer, spectators = false) {
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, spectators })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true, spectators })
  const { match } = await corp.send('inspect', { room })
  return { room, match, ...session(match) }
}

function fullBoard(board: Snapshot) {
  assert.equal(board.perspective, 'omni')
  for (const side of ['corp', 'runner'] as const) {
    assert.ok(board.view[side].hand.length && board.view[side].hand.every(card => card.id))
    assert.ok(board.view[side].deckOrder?.length)
  }
  assert.deepEqual(board.view.actions, [])
  assert.equal(board.undo, false)
  for (const field of ['chat', 'allowSpectatorChat', 'fullKey', 'watchKey', 'spectatorNames', 'canCloseViewing'])
    assert.ok(!Object.hasOwn(board, field))
}

test('guests and players cannot forge admin requests, and revocation also rejects a previous write receipt',
  { timeout: 30000 }, async t => {
    const { a, db, left, right } = await accountNodes(t)
    const guest = await left.browserGuest((await a('account')).guestCookie)
    const author = await left.peer('Author'), reader = await right.peer('Reader')
    const report = await author.send('reportBug', { page: 'home', description: 'private note', width: 320, height: 568 })
    const forged = {
      section: 'reports', page: 0, query: '', report, match: 'hidden', revision: 0, branch: 0,
      role: 'admin', admin: true, silent: true, perspective: 'omni',
    }
    for (const op of ['adminDirectory', 'adminCloseReport', 'adminSpectate', 'adminLog', 'adminReplay']) {
      await assert.rejects(guest.send(op, forged), /Sign in/)
      await assert.rejects(reader.send(op, forged), /Admin access required/)
    }
    await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Reader'")
    const other = await left.peer('Reader')
    const inbox = await reader.send('adminDirectory', { section: 'reports', page: 0, query: '' })
    assert.equal(inbox.reports[0].description, 'private note')
    const close = (who: Peer) => who.send('adminCloseReport', { report }, 'close-once')
    const closed = await close(reader)
    assert.ok(closed > 0)
    assert.equal(await close(other), closed)
    await db.query('DELETE FROM admin_accounts')
    for (const tab of [reader, other]) await assert.rejects(close(tab), /Admin access required/)
    assert.equal((await db.query('SELECT resolved_at FROM bug_reports')).rows[0].resolved_at.getTime(), closed)
  })

test('private admin spectating is read-only, follows across replicas, and stops before the next push after demotion',
  { timeout: 30000 }, async t => {
    const { db, left, right } = await accountNodes(t)
    const corp = await left.peer('North'), runner = await left.peer('South'), admin = await right.peer('Inspector')
    const { match, room, move, watch, stamp } = await deal(corp, runner)
    await corp.send('chat', { match, text: 'Ready?' })
    const before = await watch(corp), seats = [observe(corp), observe(runner)], feed = observe(admin)
    await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Inspector'")
    const { games } = await admin.send('adminDirectory', { section: 'live', page: 0, query: match })
    assert.equal(games[0].online, 2)
    assert.equal(Math.floor(games[0].lastActiveAt / 60_000) * 60_000,
      (await corp.send('inspect', { room })).lastActiveAt)
    await assert.rejects(admin.send('spectate', { match, perspective: 'omni', admin: true }), /unavailable/)
    await assert.rejects(admin.send('adminLog', stamp(before)), /live board/)
    const initial: Snapshot = await admin.send('adminSpectate', { match })
    fullBoard(initial)
    assert.equal(initial.brief.revision, before.brief.revision)
    assert.deepEqual(await admin.send('adminLog', stamp(initial)), initial.view.log)
    for (const op of ['watch', 'move', 'chat', 'spectatorChat', 'closeViewing'])
      await assert.rejects(admin.send(op, { ...stamp(initial), key: 'concede', text: 'test', scope: 'all' }), /unavailable/i)
    assert.deepEqual(await watch(corp), before)
    assert.equal((await runner.send('inspect', { room })).spectatorCount, undefined)
    await move(corp, 'keep')
    await feed.until(() => feed.boards.length > 0)
    fullBoard(feed.boards[0])
    assert.equal(feed.boards[0].brief.revision, 1)
    await db.query('DELETE FROM admin_accounts')
    await move(runner, 'keep')
    await feed.until(feed.demoted)
    await assert.rejects(admin.send('adminLog', stamp(initial)), /Admin access required/)
    assert.deepEqual(feed.boards.map(board => board.brief.revision), [1])
    assert.deepEqual(feed.ordinary, [])
    assert.equal((await watch(corp)).brief.revision, 2)
    for (const seat of seats) assert.deepEqual(seat.events, [])
  })

test('ordinary invite viewers stay visible and redacted alongside a silent admin, and unfollow stops live access',
  { timeout: 30000 }, async t => {
    const { db, peer } = await localServer(t)
    const corp = await peer('Host'), runner = await peer('Player'), admin = await peer('Staff'), viewer = await peer('Fan')
    const { room, match, move, watch, stamp } = await deal(corp, runner, true)
    const seats = [observe(corp), observe(runner)], feed = observe(admin)
    await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Staff'")
    const elevated: Snapshot = await admin.send('adminSpectate', { match })
    fullBoard(elevated)
    const { watchKey } = await watch(corp)
    const publicView: Snapshot = await viewer.send('spectate', { match, watchKey, silent: true, admin: true })
    assert.equal(publicView.perspective, 'public')
    for (const side of ['corp', 'runner'] as const) assert.ok(publicView.view[side].hand.every(card => !card.id))
    for (const seat of seats) await seat.until(() => seat.events.some(event => event.joined))
    assert.deepEqual((await watch(corp)).spectatorNames, ['Fan'])
    assert.equal((await runner.send('inspect', { room })).spectatorCount, 1)
    await assert.rejects(admin.send('spectatorChat', { match, text: 'Hello' }), /unavailable/)
    await admin.send('unfollow', { match })
    await assert.rejects(admin.send('adminLog', stamp(elevated)), /live board/)
    await move(corp, 'keep')
    await viewer.send('unfollow', { match })
    for (const seat of seats) {
      await seat.until(() => seat.events.some(event => !event.joined))
      assert.deepEqual(seat.events.map(e => [e.name, e.joined]), [['Fan', true], ['Fan', false]])
    }
    assert.deepEqual(feed.boards, [])
    assert.deepEqual(feed.events, [])
    assert.equal((await watch(runner)).spectatorNames, undefined)
  })

test('a failed admin check during publication never sends a partial set of boards', { timeout: 30000 }, async t => {
  const { db, peer } = await localServer(t)
  const corp = await peer('Host'), runner = await peer('Player'), admin = await peer('Staff')
  const { match, move } = await deal(corp, runner)
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Staff'")
  fullBoard(await admin.send('adminSpectate', { match }))

  // Both seats precede the admin. Fail the last permission read and its
  // retry. Neither seat should see an update from either aborted read.
  const peers = [corp, runner, admin]
  const feeds = peers.map(observe)
  await db.query('ALTER TABLE admin_accounts RENAME TO unavailable_roles')
  const closed = peers.map(p => once(p.ws, 'close'))
  assert.equal(await move(corp, 'keep'), 1)
  for (const [code] of await Promise.all(closed)) assert.equal(code, 1012)
  for (const feed of feeds) assert.equal(feed.ordinary.length + feed.boards.length, 0)
})

test('an elevated observer follows a guest solo game through the result without acquiring it', { timeout: 30000 }, async t => {
  const { db, peer, browserGuest } = await localServer(t)
  const player = await browserGuest('', 'a'), admin = await peer('Observer')
  const match = await player.send('solo', {
    side: 'corp', level: 0, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  await db.query("INSERT INTO admin_accounts SELECT owner FROM accounts WHERE username='Observer'")
  const { games } = await admin.send('adminDirectory', { section: 'live', page: 0, query: match })
  // Guests have no cluster presence lease and the bot is never a connected player.
  assert.equal(games[0].online, undefined)
  assert.ok(games[0].lastActiveAt >= games[0].at)
  const feed = observe(admin)
  fullBoard(await admin.send('adminSpectate', { match }))
  await session(match).move(player, 'concede')
  await feed.until(() => !!feed.boards.at(-1)?.brief.winner)
  assert.equal(feed.boards.at(-1)?.brief.winner, 'runner')
  await assert.rejects(admin.send('adminSpectate', { match }), /ended/)
  assert.equal((await admin.send('adminReplay', { match })).perspective, 'omni')
  assert.deepEqual((await admin.send('matchHistory', { query: '', page: 0, status: 0 })).games, [])
  assert.deepEqual(feed.ordinary, [])
})
