// From game/, after building trace7-server with the native feature:
// ./postgres run node --experimental-strip-types rust/checkReplicas.mjs [--debug]
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { lstatSync } from 'node:fs'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { decks } from '../catalog.ts'
import { playbackVersion, replaySignIn } from '../protocol.ts'
import { clusterChannel } from '../server/clusterEvents.ts'
import { localServer, nextPush, nextRevision, peerSeat, session, testDB, viewingClosed } from '../tests/server/testServer.ts'
import { soloSession } from './soloSession.mjs'

const game = fileURLToPath(new URL('../', import.meta.url))
const socket = game + '.postgres'
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.env.TEST_DATABASE_URL || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Run ./postgres run with DATABASE_URL and TEST_DATABASE_URL unset on this checkout.')
if (process.argv.length > 3 || (process.argv[2] && process.argv[2] !== '--debug'))
  throw Error('Usage: node rust/checkReplicas.mjs [--debug]')
process.env.TRACE7_SERVER = game + 'rust/target/' + (process.argv[2] ? 'debug' : 'release') + '/trace7-server'

function privateBoard(board, side) {
  assert.equal(board.brief.side, side)
  assert.deepEqual(board.decklist, decks['starter-' + side].cards)
  const other = board.view[side === 'corp' ? 'runner' : 'corp']
  assert(other.hand.length && other.hand.every(card => !card.id))
  assert(!board.view.corp.deckOrder && !board.view.runner.deckOrder)
}

async function blocked(db, kind, blocker) {
  const until = Date.now() + 5000
  do {
    const { rows } = await db.query(`SELECT pid FROM pg_locks WHERE locktype=$1 AND NOT granted
      AND COALESCE($2, pg_backend_pid())=ANY(pg_blocking_pids(pid))`, [kind, blocker])
    if (rows.length) return rows[0].pid
    await delay(10)
  } while (Date.now() < until)
  assert.fail('Expected a pending ' + kind + ' lock')
}

// Hold the match row until one replica has accepted a move, its client has
// disconnected, and a second replica is waiting on the same pending receipt.
async function lostReply(db, first, retry, move, id) {
  let result
  await db.query('BEGIN')
  try {
    await db.query('SELECT 1 FROM native_matches WHERE id=$1 FOR UPDATE', [move.match])
    first.ws.send(JSON.stringify({ op: 'move', ...move, id }))
    const writer = await blocked(db, 'transactionid')
    const departed = once(first.ws, 'close')
    first.ws.close()
    await departed
    result = retry.send('move', move, id)
    await blocked(db, 'advisory', writer)
  } finally {
    await db.query('ROLLBACK')
  }
  return result
}

// Account events use the same listener and peer FIFO as match events. Wait
// for one on either side of an operation, without guessing a delivery delay.
async function noBoard(db, schema, peers, send) {
  const barrier = async peer => {
    const ack = nextPush(peer.ws, e => e.profileVersion)
    const owner = peerSeat(peer.token).owner
    await db.query('SELECT pg_notify($1, $2)', [clusterChannel(schema, 'account'), 'profile:' + owner])
    await ack
  }
  const received = []
  const record = data => {
    const e = JSON.parse(data.toString())
    if (e.snapshot) received.push(e.snapshot.brief.id)
  }
  await Promise.all(peers.map(barrier))
  for (const p of peers) p.ws.on('message', record)
  try {
    await send()
    await Promise.all(peers.map(barrier))
    assert.deepEqual(received, [])
  } finally {
    for (const p of peers) p.ws.off('message', record)
  }
}

async function waitingRoom(room, host, runner, viewer, outside) {
  const watched = nextPush(host.ws, e => e.rooms?.find(r => r.spectatorCount === 1))
  const listed = nextPush(outside.ws, e => e.rooms?.find(r => r.spectatorCount === 1))
  const events = []
  host.ws.on('message', data => {
    const change = JSON.parse(data.toString()).spectatorEvent
    if (change && change.room === room) events.push([change.name, change.side, change.joined])
  })
  await viewer.send('followSpectators', { room, watch: true })
  assert.deepEqual((await watched).spectatorNames, ['viewer'])
  const masked = await listed
  assert.notEqual(masked.id, room)
  assert(!masked.spectatorNames && !masked.match)

  const both = nextPush(host.ws, e => e.rooms?.find(r => r.spectatorCount === 2))
  await runner.send('followSpectators', { room, watch: true })
  assert.deepEqual((await both).spectatorNames, ['south', 'viewer'])
  const closed = nextPush(runner.ws, e => e.spectatorRoom?.closed)
  const joined = nextPush(host.ws, e => e.spectatorEvent?.side === 'runner' ? e.spectatorEvent : undefined)
  const paired = nextPush(host.ws, e => e.rooms?.find(r => r.id === room && r.seats?.runner?.online))
  await runner.send('join', { room, side: 'runner' })
  assert((await paired).seats.corp.online)
  assert(await closed)
  assert.equal((await joined).name, 'south')
  assert.deepEqual(events, [['viewer', undefined, true], ['south', undefined, true], ['south', 'runner', true]])
  assert.deepEqual((await host.send('inspect', {room})).spectatorNames, ['viewer'])
}

function pointers(peer, match) {
  peer.ws.send(JSON.stringify({ pointerWatch: match }))
  return revision => peer.ws.send(JSON.stringify({ pointer: { match, revision, target: null } }))
}

async function replayLinks(db, match, corp, runner, viewer, guest) {
  const { watch, move } = session(match)
  const target = { match, branch: (await watch(corp)).brief.branch }
  const make = { ...target, key: null, perspective: 'corp', guests: false }
  await assert.rejects(corp.send('setReplayLink', make), /Complete the match/)
  await move(corp, 'concede')
  await assert.rejects(corp.send('setReplayLink', { ...make, perspective: 'omni' }), /own view/)
  await assert.rejects(viewer.send('setReplayLink', make))
  const link = await corp.send('setReplayLink', make, 'publish')
  assert.equal(await runner.send('replayLink', target), null)
  assert.deepEqual(await corp.send('setReplayLink', make, 'publish'), link)
  assert.equal((await watch(runner)).brief.replayRevealed, true)
  assert(!JSON.stringify([await watch(corp), await watch(runner)]).includes(link.key))
  assert(!JSON.stringify((await db.query('SELECT result FROM receipts')).rows).includes(link.key))
  const using = key => ({ match, key, formatVersion: playbackVersion, perspective: 'omni', stats: true })
  const own = await corp.send('replay', { match, perspective: 'corp', formatVersion: playbackVersion })
  assert.equal(own.perspective, 'corp')
  assert.deepEqual(await viewer.send('linkedReplay', using(link.key)), own)
  await assert.rejects(guest.send('linkedReplay', using(link.key)), { message: replaySignIn })
  const replacement = await corp.send('setReplayLink', { ...make, key: link.key, guests: true })
  assert.notEqual(replacement.key, link.key)
  await assert.rejects(viewer.send('linkedReplay', using(link.key)), /unavailable/)
  await assert.rejects(corp.send('setReplayLink', make, 'publish'), /link changed/)
  await assert.rejects(corp.send('setReplayLink', { ...target, key: link.key, revoke: true }), /link changed/)
  assert.deepEqual(await guest.send('linkedReplay', using(replacement.key)), own)
  await corp.send('setReplayLink', { ...target, key: replacement.key, revoke: true })
  await assert.rejects(viewer.send('linkedReplay', using(replacement.key)), /unavailable/)
  assert.equal((await watch(corp)).brief.replayRevealed, true)
}

async function lessonOnTwoReplicas(local, remote) {
  const match = await local.send('solo', {
    side: 'runner', runId: 'lessons', lesson: 'runnerIntro', level: 0, opponentSteps: true,
  })
  const { stamp, watch, move } = soloSession(match)
  const tabs = [local, remote]
  await Promise.all(tabs.map(watch))
  const pauses = () => tabs.map(tab => nextPush(tab.ws, ({ snapshot: s }) =>
    s?.brief.id === match && s.opponentSteps === 'paused' ? s : undefined))
  // Both sockets schedule the same reply. One move commits, and the other
  // timer must respect the resulting checkpoint.
  const first = pauses()
  await move(local, 'keep')
  const [install, mirrored] = await Promise.all(first)
  assert.deepEqual(install, mirrored)
  assert.equal(install.view.corp.clicks, 2)
  assert.equal(install.view.servers.find(s => s.id === 'hq').ice[0].id, undefined)
  await remote.send('playSpeed', { playSpeed: 'quick' })
  assert.deepEqual(await watch(local), install)
  const next = pauses()
  const id = randomUUID()
  assert.deepEqual(await Promise.all(tabs.map(tab => tab.send('opponentNext', stamp(install), id))), [null, null])
  const [draw, copy] = await Promise.all(next)
  assert.deepEqual(draw, copy)
  assert.equal(draw.view.corp.clicks, 1)
  assert.equal(draw.view.corp.hand.length, install.view.corp.hand.length + 1)
  await assert.rejects(remote.send('opponentNext', stamp(install)))
  assert.deepEqual(await watch(local), draw)
}

test('two independent loopback replicas deliver seat-specific moves and revoke remote sessions',
  { timeout: 45000 }, async t => {
    const isolated = await testDB(t)
    const { db } = isolated
    const schema = (await db.query('SELECT current_schema() AS name')).rows[0].name
    assert.match(schema, /^nr_test_[0-9a-f]{32}$/)
    const boot = () => localServer(t, {
      DATABASE_URL: isolated.url, TRACE7_BACKEND: 'native', GAME_MULTI_ACTIVE: '1', PATH: '/usr/bin:/bin',
    }, isolated)
    const [left, right] = await Promise.all([boot(), boot()])
    const corp = await left.peer('north')
    const runner = await right.peer('south')
    const unseated = await right.peer('visitor')
    const viewer = await right.peer('viewer')
    const policy = { spectators: true, livePointers: true }
    const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, ...policy })
    await waitingRoom(room, corp, runner, viewer, unseated)
    const exchanged = nextPush(viewer.ws, e => e.spectatorRoom?.match ? e.spectatorRoom : undefined)
    await Promise.all([corp, runner].map(p => p.send('ready', { room, ready: true, ...policy })))
    const { match } = await corp.send('inspect', { room })
    assert(match)
    const { watch, stamp } = session(match)
    const keep = board => ({ ...stamp(board), key: board.view.actions.find(a => a.kind === 'keep').key })
    const opening = await watch(corp)
    assert(opening.watchKey)
    assert.equal((await exchanged).watchKey, opening.watchKey)
    const roster = nextPush(corp.ws, e => e.snapshot?.spectatorNames)
    const subscribed = await viewer.send('spectate', { match, watchKey: opening.watchKey })
    assert(!subscribed.spectatorNames)
    assert.deepEqual(await roster, ['viewer'])
    const duplicate = await left.signed('viewer', viewer.cookie)
    await duplicate.send('spectate', { match, watchKey: opening.watchKey })
    await duplicate.send('unfollow', { match })
    assert.deepEqual((await watch(corp)).spectatorNames, ['viewer'])
    const otherTab = await left.signed('south', runner.cookie)
    const before = await watch(otherTab)
    await noBoard(db, schema, [corp, viewer], async () => {
      const saved = nextPush(runner.ws, e => e.snapshot?.view.manualFunding ? e.snapshot : undefined)
      await otherTab.send('move', { ...stamp(before), key: 'funding' })
      assert.equal((await saved).brief.revision, opening.brief.revision)
    })
    otherTab.ws.close()
    const move = keep(opening)
    const id = randomUUID()
    const first = await left.signed('north', corp.cookie)
    const retry = await right.signed('north', corp.cookie)
    await Promise.all([watch(first), watch(retry)])
    const delivered = nextRevision(runner.ws, match, opening.brief.revision + 1)
    const observed = nextRevision(viewer.ws, match, opening.brief.revision + 1)
    const receipt = await lostReply(db, first, retry, move, id)
    retry.ws.close()
    const next = await delivered
    privateBoard(next, 'runner')
    const publicBoard = await observed
    assert(!publicBoard.decklist && !publicBoard.watchKey && !publicBoard.spectatorNames)
    assert.deepEqual(next.spectatorNames, ['viewer'])
    for (const side of ['corp', 'runner']) assert(publicBoard.view[side].hand.every(card => !card.id))
    assert.equal(next.brief.revision, receipt)
    const reply = nextRevision(corp.ws, match, receipt + 1)
    await runner.send('move', keep(next))
    const confirmed = await reply
    privateBoard(confirmed, 'corp')
    const chat = nextPush(corp.ws, e => e.snapshot?.brief.id === match && e.snapshot.chat?.length ? e.snapshot : undefined)
    await runner.send('chat', { match, text: 'Ready' })
    const sameRevision = await chat
    assert.equal(sameRevision.brief.revision, confirmed.brief.revision)
    assert.equal(sameRevision.chat[0].text, 'Ready')
    assert(!sameRevision.chat[0].mine)

    // An untrusted routing hint cannot grant a seat.
    const owner = peerSeat('visitor').owner
    await noBoard(db, schema, [unseated], async () => {
      await db.query('SELECT pg_notify($1, $2)', [clusterChannel(schema, 'game'), JSON.stringify({ match, seats: [owner] })])
    })
    await assert.rejects(watch(unseated))

    const departed = once(corp.ws, 'close')
    corp.ws.close()
    await departed
    const resumed = await right.signed('north', corp.cookie)
    assert.deepEqual(await watch(resumed), sameRevision)
    assert.equal(await resumed.send('move', move, id), receipt)
    assert.equal((await watch(resumed)).brief.revision, receipt + 1)
    await assert.rejects(resumed.send('move', { ...move, key: 'concede' }, id))

    const secondDevice = await left.signed('north', corp.cookie)
    const message = { match, text: 'Same request from two devices.' }
    const messageId = randomUUID()
    const replies = await Promise.all([resumed, secondDevice].map(p => p.send('chat', message, messageId)))
    assert.deepEqual(replies, [2, 2])
    const log = (await watch(runner)).chat
    assert.deepEqual(log.map(line => line.text), ['Ready', message.text])
    assert(!log[1].mine)
    assert.equal((await watch(secondDevice)).chat[1].mine, true)

    // Pointers are local and ephemeral. Remote closure of a viewing link
    // must invalidate its pointer grant even at the same board revision.
    const relay = pointers(runner, match)
    pointers(viewer, match)
    pointers(resumed, match)
    await Promise.all([watch(runner), watch(resumed), viewer.send('spectate', { match, watchKey: opening.watchKey })])
    const seen = nextPush(viewer.ws, e => e.pointer)
    relay(receipt + 1)
    assert.equal((await seen).side, 'runner')
    const closed = viewingClosed(viewer, match)
    const departedViewer = nextPush(resumed.ws, e => e.spectatorEvent?.name === 'viewer' ? e.spectatorEvent : undefined)
    await secondDevice.send('closeViewing', { match, scope: 'all' })
    assert(await closed)
    assert.equal((await departedViewer).joined, false)
    const postClose = await watch(runner)
    assert(!postClose.spectatorNames)
    const leaked = []
    viewer.ws.on('message', data => {
      if (JSON.parse(data.toString()).pointer) leaked.push(true)
    })
    const active = nextPush(resumed.ws, e => e.pointer)
    relay(postClose.brief.revision)
    assert.equal((await active).side, 'runner')
    await assert.rejects(viewer.send('spectate', { match, watchKey: opening.watchKey }))
    assert.deepEqual(leaked, [])

    await replayLinks(db, match, resumed, runner, unseated, await left.browserGuest('', 'a'))
    await lessonOnTwoReplicas(resumed, secondDevice)

    const revoked = once(runner.ws, 'close')
    const origin = new URL(left.url()).origin
    const response = await fetch(origin + '/api/logout', {
      method: 'POST', headers: { origin, cookie: runner.cookie, 'content-type': 'application/json' },
      body: JSON.stringify({ user: 'south' }),
    })
    assert.equal(response.status, 200)
    assert.equal((await revoked)[0], 4001)
    privateBoard(await watch(resumed), 'corp')
  })
