import assert from 'node:assert/strict'
import test from 'node:test'
import type { RawData } from 'ws'
import type { RoomInfo, Snapshot } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextRevision, session, type Peer, verifiedSignup } from './testServer.ts'

type Policy = { private: boolean; spectators?: boolean; fullInfo?: boolean }
async function create(corp: Peer, runner: Peer, policy: Policy): Promise<string> {
  const room = await corp.send('room', { format: 'starter', side: 'corp', ...policy })
  await runner.send('join', { room, side: 'runner' })
  return room
}
async function ready(corp: Peer, runner: Peer, room: string, policy: Policy): Promise<string> {
  for (const seat of [corp, runner]) await seat.send('ready', { room, ready: true, ...policy })
  const { match } = await corp.send('inspect', { room })
  assert.ok(match)
  return match
}
function closed(peer: Peer, match: string) {
  return new Promise<void>(resolve => {
    function receive(data: RawData) {
      if (JSON.parse(data.toString()).viewingClosed !== match) return
      peer.ws.off('message', receive)
      resolve()
    }
    peer.ws.on('message', receive)
  })
}

test('Each player locks in a public back at ready. Swapping sides changes only the new deal.', async t => {
  const { peer } = await localServer(t)
  const [a, b, guest] = await Promise.all(['a', 'b', 'c'].map(peer))
  const policy = { private: true, spectators: true, fullInfo: true }
  const room = await create(a, b, policy)
  const setup = { room, ready: true, ...policy }
  const original = { corp: 'Orbit', runner: 'Koi' }
  await assert.rejects(a.send('ready', { ...setup, cardBack: 'https://example.org/custom.webp' }), /card back/)
  await a.send('ready', { ...setup, cardBack: 'Orbit' })
  assert.equal((await b.send('inspect', { room })).seats.corp.cardBack, 'Orbit')
  await b.send('ready', { ...setup, side: 'corp', cardBack: 'Koi' })
  const { match } = await a.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  const first = await watch(a)
  assert.deepEqual(first.cardBacks, original)
  assert.deepEqual((await watch(b)).cardBacks, original)
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const snap = await guest.send('spectate', { match, perspective, fullKey: first.fullKey })
    assert.deepEqual(snap.cardBacks, original)
  }
  await move(a, 'keep')
  await move(b, 'keep')
  await move(a, 'credit')
  await move(a, 'undo')
  assert.deepEqual((await watch(b)).cardBacks, original)
  await move(a, 'concede')
  for (const player of [a, b]) await player.send('swapRematch', stamp(await watch(player)))
  await a.send('ready', { ...setup, cardBack: 'Trace' })
  await b.send('ready', { ...setup, cardBack: 'Koi' })
  const next = await a.send('inspect', { room })
  assert.deepEqual((await session(next.match).watch(a)).cardBacks, { corp: 'Koi', runner: 'Trace' })
  assert.deepEqual((await b.send('replay', { match, perspective: 'runner' })).cardBacks, original)
})

test('public watching requires consent and follows only the current branch without granting a seat', { timeout: 30000 }, async t => {
  const { peer } = await localServer(t)
  const [corp, runner, viewer] = await Promise.all(['a', 'b', 'c'].map(peer))
  const closedRoom = await create(corp, runner, { private: false })
  const closedMatch = await ready(corp, runner, closedRoom, { private: false })
  await assert.rejects(viewer.send('spectate', { match: closedMatch }), /unavailable/i)
  const policy = { private: false, spectators: true }
  const room = await create(corp, runner, policy)
  await assert.rejects(runner.send('ready', { room, ready: true }), /spectator/i)
  const match = await ready(corp, runner, room, policy)
  const { watch, move, stamp } = session(match)
  const v: Snapshot = await viewer.send('spectate', { match })
  const rooms: RoomInfo[] = viewer.lobby().rooms
  assert.ok(!rooms.some(r => r.id === closedRoom))
  assert.equal(rooms.find(r => r.id === room)?.match, match)
  const request = { ...stamp(v), key: 'concede', perspective: 'omni' }
  for (const op of ['watch', 'move', 'history', 'replay', 'log', 'chat', 'closeViewing'])
    await assert.rejects(viewer.send(op, request), /unavailable/i)
  await assert.rejects(viewer.send('spectate', request))
  await assert.rejects(viewer.send('spectatorLog', request))
  assert.equal((await watch(corp)).brief.revision, 0)
  await move(corp, 'keep')
  await move(runner, 'keep')
  const earned = nextRevision(viewer.ws, match, 3)
  await move(corp, 'credit')
  const log = (v: Snapshot) => viewer.send('spectatorLog', { ...stamp(v), perspective: 'public' })
  const before = await earned
  assert.ok((await log(before)).includes('corp gains 1 credit'))
  const rewound = nextRevision(viewer.ws, match, 4)
  await move(corp, 'undo')
  const after = await rewound
  assert.equal(after.brief.branch, 1)
  assert.equal(after.step, 2)
  await assert.rejects(log(before), /rewound/i)
  assert.ok(!(await log(after)).includes('corp gains 1 credit'))
  await viewer.send('unfollow', { match })
  await assert.rejects(log(after))
  assert.equal((await viewer.send('spectate', { match })).brief.branch, 1)
})

test('private watch access is independent of the match ID and replay link, with legacy watches preserved', async t => {
  const { db, peer } = await localServer(t)
  const corp = await peer('North'), runner = await peer('South'), viewer = await peer('Observer')
  const policy = { private: true, spectators: true }
  const room = await create(corp, runner, policy)
  const match = await ready(corp, runner, room, policy)
  const { watch, stamp, move } = session(match)
  const { watchKey } = await watch(corp)
  assert.ok(watchKey && watchKey !== match && watchKey !== room)
  assert.equal((await watch(runner)).watchKey, watchKey)
  assert.equal((await viewer.send('inspect', { room })).watchKey, watchKey)
  assert(!JSON.stringify(viewer.lobby()).includes(watchKey))
  for (const key of [undefined, match, room])
    await assert.rejects(viewer.send('spectate', { match, watchKey: key }), /unavailable/i)
  await assert.rejects(viewer.send('spectate', { match, watchKey, perspective: 'runner' }), /unavailable/i)
  const viewed = await viewer.send('spectate', { match, watchKey })
  assert(!JSON.stringify(viewed).includes(watchKey))
  const log = { ...stamp(viewed), perspective: 'public' }
  assert.deepEqual(await viewer.send('spectatorLog', log), viewed.view.log)
  await move(corp, 'concede')
  const link = await corp.send('setReplayLink', { match, branch: 0, guests: false, perspective: 'corp', key: null })
  await assert.rejects(viewer.send('spectate', { match, watchKey: link.key }), /unavailable/i)
  await assert.rejects(viewer.send('linkedReplay', { match, key: watchKey }), /unavailable/i)

  // Old private deals used ID-only watch links. A retained subscription
  // still has to present the same key on every log read and board update.
  const store = matchStore(db)
  const game = await store.get('matches', match)
  game.watchKey = 'changed'
  await store.save(game)
  await assert.rejects(viewer.send('spectatorLog', log), /live board/)
  delete game.watchKey
  await store.save(game)
  assert.equal((await viewer.send('spectate', { match })).perspective, 'public')
})

test('a private full-information link authorizes each perspective of one match only', { timeout: 30000 }, async t => {
  const { peer } = await localServer(t)
  const [corp, runner, viewer] = await Promise.all(['a', 'b', 'c'].map(peer))
  const policy = { private: true, spectators: true, fullInfo: true }
  const room = await create(corp, runner, policy)
  await assert.rejects(corp.send('ready', { room, ready: true, spectators: true }), /full/i)
  const match = await ready(corp, runner, room, policy)
  const { watch, stamp, move } = session(match)
  const { fullKey, watchKey } = await watch(corp)
  assert.ok(fullKey && fullKey !== room && fullKey !== match)
  assert.ok(watchKey && watchKey !== fullKey)
  assert.equal((await watch(runner)).fullKey, fullKey)
  await assert.rejects(corp.send('spectate', { match, fullKey, perspective: 'omni' }), /seat/i)
  await runner.send('chat', { match, text: 'private correspondence' })
  const inspect = await viewer.send('inspect', { room })
  assert.equal(inspect.match, match)
  assert.ok(!JSON.stringify(inspect).includes(fullKey))
  assert.equal(viewer.lobby().rooms.length, 0)
  for (const key of [undefined, room, match, watchKey])
    await assert.rejects(viewer.send('spectate', { match, fullKey: key, perspective: 'omni' }))
  for (const perspective of ['corp', 'runner', 'omni', 'public'] as const) {
    const v: Snapshot = await viewer.send('spectate', { match, fullKey, perspective })
    assert.equal(v.perspective, perspective)
    assert.deepEqual(v.view.actions, [])
    for (const side of ['corp', 'runner'] as const) {
      assert.ok(v.view[side].hand.every(f => !!f.id === (perspective === side || perspective === 'omni')))
      assert.equal(!!v.view[side].deckOrder, perspective === 'omni')
    }
    for (const secret of [room, fullKey, 'private correspondence']) assert.ok(!JSON.stringify(v).includes(secret))
    assert.deepEqual(await viewer.send('spectatorLog', { ...stamp(v), perspective }), v.view.log)
  }
  const done = nextRevision(viewer.ws, match, 1)
  await move(corp, 'concede')
  const result = await done
  assert.equal(result.view.winner, 'runner')
  assert.equal(result.perspective, 'public')
  const ended = closed(viewer, match)
  for (const seat of [corp, runner]) await seat.send('rematch', stamp(result))
  await ended
  await assert.rejects(viewer.send('spectate', { match, fullKey, perspective: 'omni' }))
  const next = await ready(corp, runner, room, policy)
  const nextKey = (await session(next).watch(runner)).fullKey
  assert.ok(nextKey && nextKey !== fullKey)
  await assert.rejects(viewer.send('spectate', { match: next, fullKey, perspective: 'omni' }))
  await assert.rejects(viewer.send('spectate', { match: next, watchKey }))
  assert.equal(viewer.lobby().rooms.length, 0)
})

test('a spectator-only replica isolates per-socket views and honors revocation by either seat', { timeout: 45000 }, async t => {
  const { left, right, a, db } = await accountNodes(t)
  const register = async (username: string) => {
    const r = await a('register', { ...await verifiedSignup(db, username), password: 'Northern test station' })
    assert.equal(r.status, 200)
    return r.cookie
  }
  const corp = await left.signed('corp_player', await register('corp_player'))
  const runner = await left.signed('runner_player', await register('runner_player'))
  const cookie = await register('observer')
  const viewer = await right.signed('observer', cookie)
  const coach = await right.signed('observer', cookie)
  const policy = { private: false, spectators: true, fullInfo: true }
  const room = await create(corp, runner, policy)
  const match = await ready(corp, runner, room, policy)
  const { watch, move, stamp } = session(match)
  const fullKey = (await watch(corp)).fullKey!
  const full = { match, fullKey, perspective: 'omni' }
  await viewer.send('spectate', { match })
  await coach.send('spectate', full)
  const publicUpdate = nextRevision(viewer.ws, match, 1)
  const coachUpdate = nextRevision(coach.ws, match, 1)
  await move(corp, 'keep')
  const [normal, trusted] = await Promise.all([publicUpdate, coachUpdate])
  assert.ok(!JSON.stringify(viewer.lobby()).includes(fullKey))
  assert.equal(normal.spectator?.runner, '@runner_player')
  for (const side of ['corp', 'runner'] as const) {
    assert.ok(normal.view[side].hand.every(f => !f.id))
    assert.ok(trusted.view[side].hand.every(f => f.id))
  }
  await assert.rejects(viewer.send('spectatorLog', { ...stamp(normal), perspective: 'omni' }))

  const coachClosed = closed(coach, match)
  await runner.send('closeViewing', { match, scope: 'full' })
  await coachClosed
  assert.equal((await watch(corp)).fullKey, undefined)
  await assert.rejects(coach.send('spectatorLog', { ...stamp(trusted), perspective: 'omni' }))
  await assert.rejects(coach.send('spectate', full))
  const continued = nextRevision(viewer.ws, match, 2)
  await move(runner, 'keep')
  assert.equal((await continued).perspective, 'public')

  const viewerClosed = closed(viewer, match)
  await corp.send('closeViewing', { match, scope: 'all' })
  await viewerClosed
  assert.ok(!viewer.lobby().rooms.some((r: RoomInfo) => r.match === match))
  await assert.rejects(viewer.send('spectate', { match }))
  await assert.rejects(viewer.send('spectatorLog', { ...stamp(normal), perspective: 'public' }))
  await move(corp, 'credit')
  assert.equal((await watch(corp)).brief.revision, 3)
})
