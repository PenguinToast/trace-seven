import { assertFreshOffer } from './savedPosition.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { gunzipSync } from 'node:zlib'
import { localServer, nextPush, optOutOfReplaySharing, peerSeat, session } from './testServer.ts'
import { accountNodes } from './publicServer.ts'
import { matchStore } from '../../server/matchStore.ts'
import { decks } from '../../catalog.ts'
import { latest } from '../../ruleChoice.ts'
import { playbackBoard } from '../../engine/playback.ts'
import { library } from '../../lists.ts'
import { compactReplayVersion, playbackVersion, rival, type Snapshot } from '../../protocol.ts'
import { collectLog } from '../../logEvents.ts'
import { openReplay } from '../../ui/table/replayFile.ts'

test('room defaults follow the account across replicas and reflect only successful creations', async t => {
  const { left, right } = await accountNodes(t)
  const host = await left.peer('host'), tablet = await right.peer('host'), other = await right.peer('other')
  assert.equal(await host.send('roomDefaults'), null)
  const open = { side: 'corp', format: 'starter', private: false, title: 'One night only', fullInfo: true, publicFullInfo: true }
  const first = await host.send('room', open, 'initial')
  const publicDefaults = { side: 'corp', format: 'starter', isPublic: true, audience: 'public',
    hidden: 'public', openDecklists: false, allowSpectatorChat: true }
  assert.deepEqual(await tablet.send('roomDefaults'), publicDefaults)
  await other.send('join', { room: first, side: 'runner' })
  assert.equal(await other.send('roomDefaults', { owner: peerSeat(host.token).owner }), null)

  const format = latest('standard'), ruleChoice = { current: 'standard' }
  const room = await tablet.send('room', { side: 'runner', format, ruleChoice, private: true, spectators: true,
    fullInfo: true, openDecklists: true, allowSpectatorChat: false, livePointers: false })
  const view = await host.send('inspect', { room })
  assert.equal(view.format, format)
  assert.equal(view.ruleChoice, undefined)
  assert.equal(await other.send('roomDefaults'), null)
  await assert.rejects(host.send('room', { ...open, ruleChoice }))
  // Neither an invalid request nor an older command's retry can replace the last success.
  await assert.rejects(host.send('room', { ...open, private: true, spectators: true }), /requires public spectators/)
  await assert.rejects(host.send('room', { ...open, livePointers: 'on' }))
  assert.equal(await host.send('room', open, 'initial'), first)
  assert.deepEqual(await host.send('roomDefaults'), { side: 'runner', format, ruleChoice, isPublic: false,
    audience: 'link', hidden: 'link', openDecklists: true, allowSpectatorChat: false, livePointers: false })
  await host.send('room', open)
  assert.deepEqual(await tablet.send('roomDefaults'), { ...publicDefaults, audience: 'link', livePointers: false })

  // Missing flags from older clients still create a private room with viewing off.
  const legacy = await tablet.send('room', { side: 'corp', format: 'starter' })
  assert.equal((await host.send('inspect', { room: legacy })).viewing, 'off')
  assert.deepEqual(await host.send('roomDefaults'), { ...publicDefaults, isPublic: false, audience: 'off', hidden: 'off', livePointers: false })

  // Current clients make an explicit viewing choice even when both seats are open.
  for (const room of [first, legacy]) await host.send('leave', { room })
  const byLink = { ...open, spectators: 'link', publicFullInfo: false }
  await host.send('room', byLink)
  await assert.rejects(tablet.send('room', { ...byLink, publicFullInfo: true }))
  await assert.rejects(tablet.send('room', { ...byLink, spectators: 'off' }))
  assert.deepEqual(await tablet.send('roomDefaults'), { ...publicDefaults, audience: 'link', hidden: 'link', livePointers: false })
  await tablet.send('room', { ...open, spectators: 'public' })
  assert.deepEqual(await host.send('roomDefaults'), { ...publicDefaults, livePointers: false })
})

test('room identities track deck changes and departing seats without publishing private lists', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('corp'), runner = await peer('runner'), viewer = await peer('viewer')
  const room = await corp.send('room', { format: 'standard', private: true, side: 'corp' })
  // An inspection on the other socket waits for preceding pushes without
  // refreshing the viewer's copy of the directory.
  async function listed() {
    await viewer.send('inspect', { room })
    return viewer.lobby().rooms[0]
  }
  assert.equal((await listed()).identities, undefined)
  await corp.send('deck', { room, deck: library.switchyard })
  assert.deepEqual((await listed()).identities, { corp: library.switchyard.identity })
  await corp.send('deck', { room, deck: library.undertow })
  await runner.send('join', { room, side: 'runner' })
  await runner.send('deck', { room, deck: library.nightshift })
  const identities = { corp: library.undertow.identity, runner: library.nightshift.identity }
  const guest = await viewer.send('inspect', { room })
  const listing = viewer.lobby().rooms[0]
  assert.deepEqual(listing.identities, identities)
  assert.deepEqual(listing.seats, {})
  assert.notEqual(listing.id, room)
  assert.deepEqual(guest.identities, identities)
  for (const info of [listing, guest]) {
    assert.equal(info.deck, undefined)
    assert.ok(!JSON.stringify(info).includes(library.undertow.name))
    assert.ok(!JSON.stringify(info).includes('"cards"'))
  }
  const own = await corp.send('inspect', { room })
  assert.deepEqual(own.identities, identities)
  assert.deepEqual(own.deck.cards, library.undertow.cards)
  await runner.send('leave', { room })
  assert.deepEqual((await listed()).identities, { corp: identities.corp })
  await corp.send('switch', { room })
  assert.equal((await listed()).identities, undefined)
})

test('open decklists require both seats and share only starting counts at the deal', async t => {
  const { peer, db } = await localServer(t)
  const corp = await peer('North'), runner = await peer('South'), viewer = await peer('East')
  await optOutOfReplaySharing(db, corp, runner)
  const setup = { format: 'standard', side: 'corp', spectators: true, fullInfo: true }
  await assert.rejects(corp.send('room', { ...setup, openDecklists: 'yes' }))
  const room = await corp.send('room', { ...setup, openDecklists: true })
  await corp.send('deck', { room, deck: library.switchyard })
  const invite = await runner.send('inspect', { room })
  for (const info of [invite, runner.lobby().rooms[0]]) {
    assert.equal(info.openDecklists, true)
    assert.ok(!JSON.stringify(info).includes('"cards"'))
  }
  await runner.send('join', { room, side: 'runner' })
  await runner.send('deck', { room, deck: library.nightshift })
  const ready = { room, ready: true, spectators: true, fullInfo: true }
  await assert.rejects(corp.send('ready', ready), /open decklists/)
  const agree = { ...ready, openDecklists: true }
  // A ready action from an older server acknowledged spectators alone.
  const store = matchStore(db)
  const old = await store.get('rooms', room)
  Object.assign(old.seats.corp!, { ready: true, viewingConsent: 'full' })
  await store.saveRoom(old)
  await assert.rejects(runner.send('ready', agree), /opponent must review/)
  await corp.send('ready', agree)
  const waiting = await runner.send('inspect', { room })
  assert.equal(waiting.match, undefined)
  assert.ok(!JSON.stringify(waiting).includes('"above_the_law"'))
  await runner.send('ready', agree)
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  const north = await watch(corp), south = await watch(runner)
  assert.deepEqual(north.opponentDecklist, library.nightshift.cards)
  assert.deepEqual(south.opponentDecklist, library.switchyard.cards)
  assert.deepEqual(Object.keys(south.opponentDecklist!), Object.keys(library.switchyard.cards).sort())
  assert.ok(!JSON.stringify(north).includes(library.nightshift.name))
  for (const snap of [north, south]) {
    const other = snap.view[rival(snap.brief.side)]
    assert.ok(other.hand.every(f => !f.id))
    assert.equal(other.deckOrder, undefined)
    assert.ok(!('opponentDecklist' in snap.view))
  }
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const board = await viewer.send('spectate', { match, perspective, watchKey: north.watchKey, fullKey: north.fullKey })
    assert.equal(board.opponentDecklist, undefined)
  }
  await move(corp, 'concede')
  await assert.rejects(runner.send('replay', { match, perspective: 'corp' }), /shared/)
  const tape = await runner.send('replay', { match, perspective: 'runner' })
  assert.ok(!JSON.stringify(tape).includes('opponentDecklist'))
  for (const p of [corp, runner]) await p.send('rematch', stamp(await watch(p)))
  assert.equal((await runner.send('inspect', { room })).openDecklists, true)
  await assert.rejects(runner.send('ready', ready), /open decklists/)
  await corp.send('deck', { room, deck: library.undertow })
  for (const p of [corp, runner]) await p.send('ready', agree)
  const next = await runner.send('inspect', { room })
  assert.deepEqual((await session(next.match).watch(runner)).opponentDecklist, library.undertow.cards)
  assert.deepEqual((await watch(runner)).opponentDecklist, library.switchyard.cards)
})

test('A waiting Standard table rechecks both decks without revealing private cards', async (t) => {
  const { peer, db } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const room = await corp.send('room', { format: 'standard', side: 'corp' })
  await runner.send('join', { room, side: 'runner' })
  const banned = structuredClone(library.switchyard)
  delete banned.cards.above_the_law
  banned.cards.offworld_office = 1
  await assert.rejects(corp.send('deck', { room, deck: banned }), /Offworld Office is banned/)
  await runner.send('deck', { room, deck: library.nightshift })
  // Simulate a Corp that chose this deck and readied up before a list change.
  const stored = JSON.parse((await db.query('SELECT data FROM rooms WHERE id=$1', [room])).rows[0].data)
  Object.assign(stored.seats.corp, { deck: banned, ready: true })
  await db.query('UPDATE rooms SET data=$1 WHERE id=$2', [JSON.stringify(stored), room])
  await assert.rejects(runner.send('ready', { room, ready: true }), {
    message: 'Your opponent needs to choose a legal deck again.',
  })
  await assert.rejects(corp.send('ready', { room, ready: true }), /Offworld Office is banned/)
  await corp.send('deck', { room, deck: library.switchyard })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  assert.ok((await corp.send('inspect', { room })).match)
})

test(
  'private table, seat race, stale branch, restart at private access, scoped replays and rematch',
  { timeout: 30000 },
  async (t) => {
    const { peer, restart } = await localServer(t)

    let a = await peer('a')
    const others = [await peer('b'), await peer('c')]
    const title = 'Late night draft'
    const room = await a.send('room', { format: 'starter', side: 'corp', private: true, title })
    const invite = await others[0].send('inspect', { room })
    assert.equal(invite.seats.corp.name, 'Player_a')
    const id = others[0].lobby().rooms[0].id
    const identities = { corp: decks['starter-corp'].identity, runner: decks['starter-runner'].identity }
    const listing = {
      id, title, format: 'starter', private: true, seats: {}, identities,
      viewing: 'off', fullInfo: false, publicFullInfo: false, allowSpectatorChat: false,
    }
    assert.ok(!id.includes(room))
    assert.deepEqual(others[0].lobby().rooms, [{ ...listing, lastActiveAt: invite.lastActiveAt, status: 'open', identities: { corp: identities.corp } }])
    await assert.rejects(others[0].send('inspect', { room: id }))
    await assert.rejects(others[0].send('join', { room: id, side: 'runner' }))
    // A reply to the winner cannot tell us when the other socket has
    // received its redacted listing. Subscribe before racing for the seat.
    const preparing = others.map(p => nextPush(p.ws, e =>
      e.rooms?.find(r => r.title === title && r.status === 'preparing')))
    const races = await Promise.allSettled(others.map((p) => p.send('join', { room, side: 'runner' })))
    assert.equal(races.filter((x) => x.status === 'fulfilled').length, 1)
    const idx = races.findIndex((x) => x.status === 'fulfilled')
    let b = others[idx],
      stranger = others[1 - idx]
    const joined = await b.send('inspect', { room })
    await preparing[1 - idx]
    assert.deepEqual(stranger.lobby().rooms, [{ ...listing, lastActiveAt: joined.lastActiveAt, status: 'preparing' }])
    const d = { room, deck: decks['starter-corp'] }
    await a.send('deck', d)
    await a.send('ready', { room, ready: true })
    await assert.rejects(a.send('deck', { room, deck: { ...d.deck, cards: {} } }))
    assert.equal((await a.send('inspect', { room })).seats.corp.ready, true)
    await a.send('deck', d)
    assert.equal((await a.send('inspect', { room })).seats.corp.ready, false)
    assert.deepEqual((await b.send('inspect', { room })).deck.cards, decks['starter-runner'].cards)
    const ready = () => Promise.all([a, b].map((p) => p.send('ready', { room, ready: true })))
    const playing = nextPush(b.ws, e => e.rooms?.find(r => r.id === room && r.match))
    await ready()
    const match = (await b.send('inspect', { room })).match
    assert.ok(match)
    await playing
    assert.equal(b.lobby().rooms.find((r: { id: string }) => r.id === room)?.match, match)
    await assert.rejects(stranger.send('inspect', { room }), /Table unavailable/)
    await assert.rejects(stranger.send('watch', { match }))
    const { watch, stamp } = session(match)
    const opening = await watch(a)
    assert.equal(opening.opponentDecklist, undefined)
    const first = opening.view
    assert(first.runner.hand.every((f) => !f.id))
    const body = (s: Snapshot, key: string) => ({ ...stamp(s), key })
    const move = async (p: typeof a, kind: string, server?: string) => {
      const s = await watch(p)
      const key = s.view.actions.find((t) => t.kind === kind && (!server || t.server === server))?.key || kind
      const request = body(s, key),
        id = randomUUID()
      return { revision: await p.send('move', request, id), id, request }
    }
    await move(a, 'keep')
    await move(b, 'keep')
    const receipt = await move(a, 'credit')
    const log = async (p: typeof a): Promise<string[]> =>
      p.send('log', { ...body(await watch(p), ''), perspective: 'omni' })
    assert.ok((await log(a)).includes('corp gains 1 credit'))
    await assert.rejects(stranger.send('log', { match, branch: 0, revision: receipt.revision }))
    assert.equal(await a.send('move', receipt.request, receipt.id), receipt.revision)
    assert.ok((await watch(a)).undo)
    await move(a, 'undo')
    assert.equal((await watch(a)).brief.branch, 1)
    assert.ok(!(await log(a)).includes('corp gains 1 credit'))
    await assert.rejects(a.send('log', { match, branch: 0, revision: receipt.revision }))
    await assert.rejects(a.send('move', receipt.request))
    for (let i = 0; i < 3; i++) await move(a, 'credit')
    await move(a, 'end-turn')
    const disc = (await watch(a)).view.actions
    if (disc.length) await move(a, disc[0].kind)
    await move(b, 'run', 'rd')
    await move(b, 'continue')
    const before = await watch(b)
    assert.equal(before.view.phase, 'access')
    assert.ok(before.view.focus?.id)
    assert.equal((await watch(a)).view.focus, undefined)
    assert.equal(before.undo, false)
    const runnerLog = await log(b)
    assert.ok(runnerLog.some((entry) => entry.startsWith('Access ')))
    assert.ok(!(await log(a)).some((entry) => entry.startsWith('Access ')))
    await restart()
    a = await peer(a.token)
    b = await peer(b.token)
    stranger = await peer(stranger.token)
    assert.deepEqual(await watch(b), before)
    // The same listing survives restart without disclosing private access.
    await assert.rejects(stranger.send('inspect', { room }), /Table unavailable/)
    const restored = b.lobby().rooms.find((r: { id: string }) => r.id === room)
    assert.equal(restored.match, match)
    assert.equal(restored.side, 'runner')
    assert.equal(restored.seats.corp.deck, undefined)
    assert.deepEqual(stranger.lobby().rooms, [{ ...listing, lastActiveAt: restored.lastActiveAt, status: 'playing' }])
    const saved = b.lobby().games.find((g: { id: string }) => g.id === match)
    assert.deepEqual(saved.identities, { corp: first.corp.identity.id, runner: first.runner.identity.id })
    assert.deepEqual(saved.score, { turn: before.view.turn, corp: before.view.corp.points, runner: before.view.runner.points })
    assert(!stranger.lobby().games.some((g: { id: string }) => g.id === match))
    assert.deepEqual(await log(b), runnerLog)
    assert.equal(await a.send('move', receipt.request, receipt.id), receipt.revision)
    await assert.rejects(a.send('move', { ...receipt.request, key: 'concede' }, receipt.id))
    await move(b, 'choice')
    await move(a, 'concede')
    const replay = (p: typeof a, perspective: string) => p.send('replay', { match, perspective })
    const recorded = await replay(a, 'corp')
    const compressed = (perspective: string) => a.send('replay', { match, perspective, compression: 'gzip', formatVersion: compactReplayVersion })
    const response = await compressed('corp')
    assert.equal(response.encoding, 'gzip')
    assert(Buffer.byteLength(JSON.stringify(response)) < Buffer.byteLength(JSON.stringify(recorded)))
    const { tape, gzip } = await openReplay(response)
    assert.deepEqual(tape, recorded)
    assert.equal(gzip, undefined)
    const compact = JSON.parse(gunzipSync(Buffer.from(response.data, 'base64')).toString())
    assert.equal(compact.formatVersion, compactReplayVersion)
    assert(!('decisions' in compact))
    assert.deepEqual(compact.decisionMessages, recorded.decisionMessages)
    assert(compact.views.every((v: any) => !('log' in v) && !('prompt' in v) &&
      v.actions.every((a: any) => !('label' in a)) && v.logMessages.every((l: any) => !('raw' in l))))
    assert.deepEqual(await a.send('replay', { match, perspective: 'corp', formatVersion: compactReplayVersion }), compact)
    const playback = { match, perspective: 'corp', formatVersion: playbackVersion }
    const current = await a.send('replay', playback)
    const file = await openReplay(await a.send('replay', { ...playback, compression: 'gzip' }))
    assert.deepEqual(JSON.parse(gunzipSync(Buffer.from(await (await file.gzip!()).arrayBuffer())).toString()), current)
    assert.equal(current.formatVersion, playbackVersion)
    assert.deepEqual(current.deckFormats, { corp: 'starter', runner: 'starter' })
    assert.deepEqual(file.tape.deckFormats, current.deckFormats)
    assert.deepEqual(file.tape.views.map(v => v.log), recorded.views.map((v: Snapshot['view']) => v.log))
    assert(!('views' in current || 'decisions' in current || 'decisionMessages' in current))
    assert.doesNotMatch(JSON.stringify(current), /"(actions|promptMessage|wireKey|pause|stops|menu|route|deckOrder|input|manualWindows)":/)
    assert(current.steps.some(({ move }: any) => move.actor === 'runner' && move.kind === 'private'))
    await assert.rejects(stranger.send('replay', playback))
    const older = await a.send('replay', { match, perspective: 'corp', compression: 'gzip' })
    assert.deepEqual(JSON.parse(gunzipSync(Buffer.from(older.data, 'base64')).toString()), recorded)
    assert.deepEqual(await log(a), collectLog(recorded.views))
    assert.deepEqual(await b.send('log', body(before, '')), runnerLog)
    assert.deepEqual(recorded.views[0], { ...playbackBoard(first), log: first.log, actions: [] })
    assert(!JSON.stringify(recorded).includes('deckOrder'))
    assert(recorded.views.every((v: any) => v.runner.hand.every((f: any) => !f.id)))
    assert((await watch(a)).brief.shared && (await watch(b)).brief.shared)
    assert.deepEqual(await replay(b, 'corp'), recorded)
    assert.deepEqual((await openReplay(await compressed('runner'))).tape, await replay(b, 'runner'))
    assert((await replay(a, 'omni')).views[0].runner.deckOrder.length)
    assert.deepEqual((await openReplay(await compressed('omni'))).tape, await replay(a, 'omni'))
    await assert.rejects(a.send('rewind', { ...stamp(await watch(a)), to: 0 }), /shared/)
    await assert.rejects(replay(stranger, 'corp'))
    for (const p of [a, b]) await p.send('rematch', stamp(await watch(p)))
    await ready()
    assert.notEqual((await b.send('inspect', { room })).match, match)
    assert.deepEqual(await replay(a, 'corp'), recorded)
  },
)

test('rematch offers require agreement on sides and never hand over the opponent’s deck', async t => {
  const { peer, db } = await localServer(t)
  const corp = await peer('North'), runner = await peer('South')
  await optOutOfReplaySharing(db, corp, runner)
  const room = await corp.send('room', { format: 'standard', side: 'corp', name: 'Ignored' })
  await runner.send('join', { room, side: 'runner', name: 'South' })
  await corp.send('deck', { room, deck: library.switchyard })
  await runner.send('deck', { room, deck: library.nightshift })
  for (const player of [corp, runner]) await player.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  await move(corp, 'concede')
  const offer = { ...stamp(await watch(corp)), accept: false }
  const accept = { ...offer, accept: true }
  await corp.send('share', offer)
  await corp.send('swapRematch', offer)
  const result = (await watch(runner)).brief
  assert.deepEqual(result.opponent, { name: 'North', account: true, share: true, rematch: true })
  // Conditional offers from older clients cannot disclose an unaccepted view.
  await assert.rejects(runner.send('replay', { match, perspective: 'corp' }), /shared/)
  assert.ok(result.swapSides)
  await corp.send('dismissOffer', { ...offer, offer: 'share', by: 'corp' })
  await assert.rejects(runner.send('share', accept), /offer changed/)
  await assert.rejects(runner.send('rematch', accept), /agree on sides/)
  await runner.send('dismissOffer', { ...offer, offer: 'swapRematch', by: 'corp' })
  assert.equal((await watch(corp)).brief.rematch, false)
  await assert.rejects(runner.send('swapRematch', accept), /offer changed/)
  await runner.send('swapRematch', offer)
  await corp.send('swapRematch', accept)
  const next = await corp.send('inspect', { room })
  assert.equal(next.side, 'runner')
  assert.equal(next.match, undefined)
  assert.equal(next.deck, undefined)
  assert.equal((await runner.send('inspect', { room })).deck, undefined)
  assert.ok(!next.seats.corp.ready && !next.seats.runner.ready)
  await assert.rejects(corp.send('chat', { match, text: 'old game' }), /rematch/)
  await assert.rejects(corp.send('dismissOffer', { ...offer, offer: 'swapRematch', by: 'runner' }))
  await assert.rejects(corp.send('replay', { match, perspective: 'runner' }))
  await runner.send('share', offer)
  await corp.send('share', accept)
  await assert.rejects(runner.send('dismissOffer', { ...offer, offer: 'share', by: 'runner' }))
  assert.ok((await watch(corp)).brief.shared)
})

test(
  'rewinding past a response survives reconnect, masks private decisions, and requires both seats',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let [a, b, c] = [await peer('a'), await peer('b'), await peer('c')]
    const room = await a.send('room', { side: 'corp', format: 'starter', private: true })
    await b.send('join', { room, side: 'runner' })
    for (const [p, deck] of [
      [a, 'starter-corp'],
      [b, 'starter-runner'],
    ] as const) {
      await p.send('deck', { room, deck: decks[deck] })
      await p.send('ready', { room, ready: true })
    }
    const match = (await a.send('inspect', { room })).match
    const { watch, history, stamp, move } = session(match)
    const opening = await watch(a)
    await move(a, 'keep')
    await move(b, 'keep')
    for (let i = 0; i < 3; i++) await move(a, 'credit')
    await move(a, 'end-turn')
    const discard = await watch(a)
    assert.match(discard.view.prompt!, /Discard/)
    await move(a, 'select')
    const mine = await history(a),
      theirs = await history(b)
    assert.ok(mine.at(-1)!.label.includes(discard.view.actions[0].label))
    assert.equal(theirs.at(-1)!.label, 'Corp decision')
    const { event, eventMessage, ...masked } = theirs.at(-1)!
    // The reference transcript preserves the original lowercase seat name.
    // The rewind picker translates the structured message independently.
    assert.equal(eventMessage?.raw, 'corp discards 1')
    assert.deepEqual(eventMessage?.message, { key: 'Corp discards {n}', args: { n: 1 } })
    assert.equal(event, 'Corp discards 1')
    assert.deepEqual(masked.labelMessage, { key: 'Corp decision' })
    assert.ok(!JSON.stringify(masked).includes(discard.view.actions[0].label))
    assert.equal(theirs.filter(p => /^corp gains 1 credit$/i.test(p.event ?? '')).length, 3)
    assert.equal(mine.at(-1)!.rev, discard.brief.revision)
    assert.deepEqual(
      mine.map((x) => x.rev),
      Array.from({ length: mine.length }, (_, i) => i),
    )

    for (const op of ['chat', 'history', 'rewind', 'answer'])
      await assert.rejects(c.send(op, { match }), /Table unavailable/)
    await assert.rejects(a.send('chat', { match, text: '  ' }))
    await assert.rejects(a.send('chat', { match, text: 'x'.repeat(501) }))
    // The Runner has responded to the discard, so the Corp now needs
    // permission to change it even though the discard itself was private.
    await move(b, 'credit')
    const table = await watch(b)
    for (let i = 0; i < 64; i++) await b.send('chat', { match, text: 'Note ' + i, side: 'corp' })
    const message = { match, text: '  Can we redo the discard?  ' },
      receipt = randomUUID()
    assert.equal(await a.send('chat', message, receipt), 65)
    assert.equal(await a.send('chat', message, receipt), 65)
    const chat = (await watch(b)).chat!
    assert.equal(chat.length, 64)
    assert.ok(chat[0].at > 0 && chat.at(-1)!.at >= chat[0].at)
    assert.deepEqual(chat[0], { n: 2, text: 'Note 1', side: 'runner', name: 'Player_b', mine: true, at: chat[0].at })
    assert.deepEqual(chat.at(-1), {
      n: 65, text: 'Can we redo the discard?', side: 'corp', name: 'Player_a', at: chat.at(-1)!.at,
    })
    assert.deepEqual(stamp(await watch(b)), stamp(table))
    await a.send('rewind', { ...stamp(table), to: discard.brief.revision })
    const pending = await watch(b)
    assert.deepEqual(pending.rewind!.point, masked)
    assert.deepEqual((await watch(a)).rewind!.point, (await history(a)).at(-2))
    const approval = { ...stamp(pending), proposal: pending.rewind!.proposal, agree: true }
    await assert.rejects(a.send('answer', approval))
    await assert.rejects(b.send('answer', { ...approval, proposal: 'wrong' }))
    await assert.rejects(move(a, 'undo'))
    await assert.rejects(move(b, 'credit'))
    await assert.rejects(b.send('rewind', { ...stamp(pending), to: 0 }))
    await restart()
    a = await peer('a')
    b = await peer('b')
    assert.deepEqual(await watch(b), pending)
    await b.send('chat', { match, text: 'OK' })
    const answered = await Promise.allSettled([b.send('answer', approval), b.send('answer', approval)])
    assert.equal(answered.filter((d) => d.status === 'fulfilled').length, 1)
    const restored = await watch(a)
    assert.ok(!(await history(b)).some(p => p.event === event))
    assertFreshOffer(restored.view, discard.view)
    assert.equal(restored.rewind, undefined)
    assert.deepEqual(restored.lastRewind, { by: 'corp', count: 2, branch: 1, turn: discard.view.turn })
    assert.equal(restored.undo, false)
    assert.equal(restored.chat!.at(-1)!.n, 66)
    assert.equal(restored.brief.branch, table.brief.branch + 1)

    // Only a live ancestor may be selected. Cancel and decline each leave
    // the board alone and invalidate stale answers, including after re-offer.
    await assert.rejects(b.send('rewind', { ...stamp(restored), to: table.brief.revision }))
    for (const p of [b, a]) {
      await b.send('rewind', { ...stamp(await watch(b)), to: 0 })
      const state = await watch(p)
      await assert.rejects(a.send('answer', { ...approval, ...stamp(state) }))
      await p.send('answer', { ...stamp(state), proposal: state.rewind!.proposal, agree: false })
      assert.deepEqual((await watch(a)).view, restored.view)
    }
    await b.send('rewind', { ...stamp(await watch(b)), to: 0 })
    const offer = await watch(a)
    await a.send('answer', { ...stamp(offer), proposal: offer.rewind!.proposal, agree: true })
    assertFreshOffer((await watch(a)).view, opening.view)
    assert.deepEqual(await history(a), [])
    await move(a, 'keep')
    assert.deepEqual(
      (await history(a)).map((x) => x.rev),
      [0],
    )
    await assert.rejects(a.send('rewind', { ...stamp(await watch(a)), to: discard.brief.revision }))
    await move(b, 'concede')
    await a.send('chat', { match, text: 'Good game!' })
    assert.equal((await watch(b)).chat?.at(-1)?.text, 'Good game!')
    const replay = await b.send('replay', { match, perspective: 'runner' })
    assert.equal(replay.views.length, 3)
  },
)
