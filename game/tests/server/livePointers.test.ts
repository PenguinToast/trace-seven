import assert from 'node:assert/strict'
import test from 'node:test'
import { localServer, session, type Peer } from './testServer.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { BoardPointer } from '../../protocol.ts'

function reader(peer: Peer, match: string) {
  const pointers: BoardPointer[] = []
  peer.ws.on('message', raw => {
    const { pointer } = JSON.parse(String(raw))
    if (pointer) pointers.push(pointer)
  })
  peer.ws.send(JSON.stringify({ pointerWatch: match }))
  return pointers
}

test('live pointers require both seats and relay only current public targets to subscribed players and viewers', async t => {
  const { db, peer } = await localServer(t)
  const corp = await peer('corp'), runner = await peer('runner'), viewer = await peer('viewer'), stranger = await peer('other')
  const room = await corp.send('room', { side: 'corp', format: 'starter', spectators: true, fullInfo: true, livePointers: true })
  await runner.send('join', { room, side: 'runner' })
  assert.equal((await runner.send('inspect', { room })).livePointers, true)
  const ready = { room, ready: true, spectators: true, fullInfo: true, livePointers: true }
  await assert.rejects(corp.send('ready', { ...ready, livePointers: undefined }), /agree to live pointers/)
  const store = matchStore(db)
  const old = await store.get('rooms', room)
  Object.assign(old.seats.corp!, { ready: true, viewingConsent: 'full' })
  await store.saveRoom(old)
  await assert.rejects(runner.send('ready', ready), /opponent must review/)
  for (const p of [corp, runner]) await p.send('ready', ready)
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  const board = await watch(corp), revision = board.brief.revision
  assert.equal(board.livePointers, true)
  const peers = [corp, runner, viewer, stranger]
  const [own, opponent, spectator, outsider] = peers.map(p => reader(p, match))
  const publicBoard = await viewer.send('spectate', { match, watchKey: board.watchKey })
  assert.equal(publicBoard.livePointers, true)
  // An ordered reply fences the preceding frames, including dropped inputs.
  const flush = async () => { await Promise.all(peers.map(p => p.send('roomDefaults'))) }
  await flush()
  const target = { kind: 'server', id: 'hq', x: 25, y: 75 }
  function send(p: Peer, where: unknown, rev = revision) {
    p.ws.send(JSON.stringify({ pointer: { side: 'runner', match, revision: rev, target: where } }))
  }
  send(viewer, target)
  send(stranger, target)
  send(corp, { ...target, kind: 'card', id: board.view.corp.hand[0].uid })
  send(corp, { ...target, x: 101 })
  send(corp, target, revision + 1)
  send(corp, { ...target, secret: 'discard me' })
  send(corp, null)
  await corp.send('roomDefaults')
  await flush()
  assert.deepEqual(own, [])
  assert.deepEqual(outsider, [])
  assert.deepEqual(opponent, [target, null].map(t => ({ side: 'corp', match, revision, target: t })))
  assert.deepEqual(spectator, opponent)
  assert.equal((await watch(corp)).brief.revision, revision)
  await viewer.send('spectate', { match, fullKey: board.fullKey, perspective: 'omni' })
  await corp.send('closeViewing', { match, scope: 'full' })
  send(runner, target)
  await runner.send('roomDefaults')
  await flush()
  assert.equal(own.length, 1)
  assert.equal(spectator.length, 2)

  await move(corp, 'keep')
  send(corp, target) // old revision
  await move(runner, 'concede')
  const ended = await watch(corp)
  send(corp, target, ended.brief.revision)
  await corp.send('roomDefaults')
  await flush()
  assert.equal(opponent.length, 2)
  for (const p of [corp, runner]) await p.send('rematch', stamp(await watch(p)))
  assert.equal((await runner.send('inspect', { room })).livePointers, true)
  await assert.rejects(runner.send('ready', { ...ready, livePointers: false }), /agree to live pointers/)
})

test('with spectators off, only an explicitly enabled room relays pointers between seats', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('north'), runner = await peer('south')
  for (const livePointers of [undefined, false, true]) {
    const room = await corp.send('room', { side: 'corp', format: 'starter', livePointers })
    await runner.send('join', { room, side: 'runner' })
    for (const p of [corp, runner]) await p.send('ready', { room, ready: true, livePointers: true })
    const { match } = await corp.send('inspect', { room })
    const { watch } = session(match)
    const board = await watch(corp)
    assert.equal(!!board.livePointers, !!livePointers)
    assert.equal(board.viewing, undefined)
    const opponent = reader(runner, match)
    await watch(runner)
    corp.ws.send(JSON.stringify({ pointerWatch: match }))
    const pointer = { match, revision: board.brief.revision, target: { kind: 'server', id: 'rd', x: 30, y: 60 } }
    corp.ws.send(JSON.stringify({ pointer }))
    await watch(corp)
    await watch(runner)
    assert.deepEqual(opponent, livePointers ? [{ ...pointer, side: 'corp' }] : [])
  }
})
