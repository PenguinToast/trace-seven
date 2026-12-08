import test from 'node:test'
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { gunzipSync } from 'node:zlib'
import { localServer, optOutOfReplaySharing, session } from './testServer.ts'
import { matchStore } from '../../server/matchStore.ts'
import { decks } from '../../catalog.ts'
import { playbackBoard } from '../../engine/playback.ts'
import { library } from '../../lists.ts'
import { getChapter } from '../../story/index.ts'
import { adaptiveLevel, campaignId, compactReplayVersion, playbackVersion, movePrefix, retiredChapter, rival, type Snapshot } from '../../protocol.ts'
import { collectLog } from '../../logEvents.ts'
import { openReplay } from '../../ui/table/replayFile.ts'

function withHandClosed({ view }: Snapshot) {
  const other = rival(view.side)
  const hand = view[other].hand.map((_, i) => ({ uid: 'hidden-' + i }))
  return { ...view, [other]: { ...view[other], hand } }
}

// Bot moves advance the revision, including the opening mulligan.
async function afterBot(watch: () => Promise<Snapshot>) {
  for (let i = 0; i < 160; i++) {
    const state = await watch()
    assert.equal(state.botError, undefined)
    if (state.brief.winner || state.view.decision === state.brief.side) return state
    assert.equal(state.instruction, undefined) // Never expose the bot's planned action.
    await new Promise((resolve) => setTimeout(resolve, 25))
  }
  throw Error('Bot did not pass control to the player')
}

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
    assert.deepEqual(others[0].lobby().rooms, [{ ...listing, status: 'open', identities: { corp: identities.corp } }])
    await assert.rejects(others[0].send('inspect', { room: id }))
    await assert.rejects(others[0].send('join', { room: id, side: 'runner' }))
    const races = await Promise.allSettled(others.map((p) => p.send('join', { room, side: 'runner' })))
    assert.equal(races.filter((x) => x.status === 'fulfilled').length, 1)
    const idx = races.findIndex((x) => x.status === 'fulfilled')
    let b = others[idx],
      stranger = others[1 - idx]
    assert.deepEqual(stranger.lobby().rooms, [{ ...listing, status: 'preparing' }])
    const d = { room, deck: decks['starter-corp'] }
    await a.send('deck', d)
    await a.send('ready', { room, ready: true })
    await assert.rejects(a.send('deck', { room, deck: { ...d.deck, cards: {} } }))
    assert.equal((await a.send('inspect', { room })).seats.corp.ready, true)
    await a.send('deck', d)
    assert.equal((await a.send('inspect', { room })).seats.corp.ready, false)
    assert.deepEqual((await b.send('inspect', { room })).deck.cards, decks['starter-runner'].cards)
    const ready = () => Promise.all([a, b].map((p) => p.send('ready', { room, ready: true })))
    await ready()
    const match = (await b.send('inspect', { room })).match
    assert.ok(match)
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
    assert.deepEqual(stranger.lobby().rooms, [{ ...listing, status: 'playing' }])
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
  'chapter archives and practice rematches retain the original branches',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart, db } = await localServer(t)
    let a = await peer('a')
    const flags = { contact: 'beto', route: 'conduit', custody: 'decoy', body: 'clinic', tape: 'commission' }
    const match = await a.send('solo', { side: 'corp', chapter: 10, runId: 'campaign', flags, level: 1, cardBack: 'Koi' })
    await session(match).move(a, 'concede')
    await restart()
    a = await peer('a')
    const archived = (await session(match).watch(a)).brief
    assert.equal(archived.campaign, campaignId)
    assert.deepEqual(archived.storyFlags, flags)
    assert.equal(archived.mission, 'seal')
    assert.equal(getChapter(archived.chapter!, archived.storyFlags).side, 'corp')
    const replay = await a.send('rematch', { match, cardBack: 'Orbit' })
    const { brief: practice, cardBacks } = await session(replay).watch(a)
    assert.deepEqual(cardBacks, { corp: 'Orbit', runner: 'Classic' })
    assert.deepEqual(practice.storyFlags, flags)
    assert.equal(practice.campaign, campaignId)
    assert.equal(practice.chapter, 10)
    assert.equal(practice.runId, 'practice')
    assert.equal(practice.mission, 'seal')
    const tape = await a.send('replay', { match, perspective: 'omni' })
    assert.equal(tape.views[0].mission.id, 'seal')
    assert.deepEqual(tape.cardBacks, { corp: 'Koi', runner: 'Classic' })
    const early = await a.send('solo', { side: 'corp', chapter: 4, runId: 'practice', flags, level: 0 })
    assert.deepEqual((await session(early).watch(a)).brief.storyFlags, { contact: 'beto', route: 'conduit' })

    // Earlier archives recorded decks and the player seat without story choices.
    const stored = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
    delete stored.campaign
    delete stored.storyFlags
    delete stored.seats.corp.cardBack
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])
    const { brief: legacy, cardBacks: legacyBacks } = await session(match).watch(a)
    assert.deepEqual(legacyBacks, { corp: 'Classic', runner: 'Classic' })
    assert.deepEqual((await a.send('replay', { match, perspective: 'corp' })).cardBacks, legacyBacks)
    assert.ok(retiredChapter(legacy))
    assert.deepEqual(legacy.storyFlags, { address: 'seal', route: 'conduit', custody: 'decoy' })
  },
)

test(
  'Full games retain their story and ordinary rules after restart and rematch',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let a = await peer('a')
    const match = await a.send('solo', { side: 'corp', chapter: 9, runId: 'story', level: 1 })
    const { watch, move } = session(match)
    const opening = await watch(a)
    assert.equal(opening.brief.mission, 'ballots')
    assert.equal(opening.brief.fullGame, true)
    assert.equal(opening.view.mission, undefined)
    assert.equal(opening.view.servers.length, 3)
    await restart()
    a = await peer('a')
    await move(a, 'keep')
    assert.equal((await afterBot(() => watch(a))).view.mission, undefined)
    await move(a, 'concede')
    const again = await session(await a.send('rematch', { match })).watch(a)
    assert.equal(again.brief.runId, 'practice')
    assert.equal(again.brief.fullGame, true)
    assert.equal(again.view.mission, undefined)
  },
)

test(
  'a retired guided match keeps its board and objective without borrowing the new campaign script',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart, db } = await localServer(t)
    let a = await peer('a')
    const setup = { side: 'corp', chapter: 4, runId: 'lessons', level: 0 }
    const match = await a.send('solo', setup)
    const { watch, move } = session(match)
    const first = await watch(a)
    assert.ok(first.instruction)
    assert.ok(!retiredChapter(first.brief))
    const stored = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
    delete stored.campaign
    await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(stored)])
    await restart()
    a = await peer('a')
    const saved = await watch(a)
    assert.ok(retiredChapter(saved.brief))
    assert.ok(first.openHands && !saved.openHands)
    assert.deepEqual(saved.view, withHandClosed(first))
    assert.equal(saved.independent, true)
    assert.equal(saved.instruction, undefined)
    await move(a, 'keep')
    await afterBot(() => watch(a))
    await move(a, 'concede')
    const tape = await a.send('replay', { match, perspective: 'corp' })
    assert.deepEqual(tape.views[0].mission, first.view.mission)
    const rematch = await session(await a.send('rematch', { match })).watch(a)
    assert.ok(retiredChapter(rematch.brief))
    assert.equal(rematch.instruction, undefined)
    const fresh = await session(await a.send('solo', setup)).watch(a)
    assert.ok(!retiredChapter(fresh.brief))
    assert.ok(fresh.instruction)
  },
)

test(
  'mission deals resume and rewind through PostgreSQL while ordinary games ignore supplied missions',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let a = await peer('a')
    const match = await a.send('solo', { side: 'corp', chapter: 4, runId: 'practice', level: 1 })
    const opening = await session(match).watch(a)
    assert.equal(opening.view.mission?.id, 'line')
    assert.equal(opening.opponentDecklist, undefined)
    assert.ok(opening.view.servers.some((s) => s.id === 'remote1' && s.ice.length))

    const ordinary = await a.send('solo', {
      side: 'corp',
      deck: decks['starter-corp'],
      enemy: 'starter-runner',
      level: 1,
      mission: 'seal',
    })
    const normal = session(ordinary)
    const { view: initial } = await normal.watch(a)
    assert.equal(initial.mission, undefined)
    await normal.move(a, 'funding')
    await restart()
    a = await peer('a')
    await normal.watch(a)
    await normal.move(a, 'keep')
    assert.equal((await normal.watch(a)).view.mission, undefined)
    const log = await a.send('log', { match: ordinary, revision: 2, branch: 0 })
    assert.deepEqual(log, [...initial.log, 'corp keeps their hand'])

    const { move, watch, stamp } = session(match)
    await move(a, 'keep')
    for (let i = 0; i < 80; i++) {
      if ((await watch(a)).view.phase === 'action') break
      await new Promise((resolve) => setTimeout(resolve, 25))
    }
    await move(a, 'credit')
    await move(a, 'undo')
    assert.deepEqual((await watch(a)).view.mission, opening.view.mission)
    await a.send('rewind', { ...stamp(await watch(a)), to: 0 })
    assert.deepEqual((await watch(a)).view, opening.view)
  },
)

test(
  'guided decisions survive a rewind and restart, then free play releases only that lesson',
  { timeout: 20000 },
  async (t) => {
    const { peer, restart } = await localServer(t)
    let a = await peer('a')
    const setup = { side: 'runner', chapter: 1, level: 0 }
    const match = await a.send('solo', { ...setup, runId: 'lessons' })
    const { watch, stamp, move } = session(match)
    const runnerDecision = (id: string) => afterBot(() => session(id).watch(a))
    const follow = (snap: Snapshot) => {
      assert.ok(snap.instruction)
      return a.send('move', { ...stamp(snap), key: snap.instruction.key })
    }
    const first = await runnerDecision(match)
    assert.equal(first.brief.lesson, 'runnerIntro')
    assert.equal(first.opponentDecklist, undefined)
    assert.equal(first.instruction?.number, 1)
    assert.equal(first.openHands, true)
    assert.deepEqual(first.lessonBoard, [])
    assert.ok(first.view.corp.hand.some(f => f.id === 'superconducting_hub'))
    assert.equal(first.view.corp.deckOrder, undefined)
    assert.ok(first.view.servers.every(s => !s.ice.length))
    await follow(first)
    const attack = await runnerDecision(match)
    assert.equal(attack.instruction?.number, 2)
    assert.deepEqual(attack.lessonBoard, ['hq', 'ice', 'clicks', 'credits', 'bothCredits'])
    assert.equal(attack.view.servers.find(s => s.id === 'hq')!.ice[0].id, undefined)
    assert.ok(attack.view.corp.hand.every(f => f.id && f.id !== 'superconducting_hub'))
    assert.equal(attack.view.corp.discard[0].id, undefined)
    await follow(attack)
    const hq = await runnerDecision(match)
    assert.equal(hq.instruction?.number, 3)
    assert.equal(hq.view.servers.find(s => s.id === 'hq')!.ice[0].id, 'palisade')
    assert.equal(hq.view.runner.clicks, 3)

    await move(a, 'concede')
    const loss = await watch(a)
    assert.equal(loss.brief.winner, 'corp')
    await a.send('rewind', { ...stamp(loss), to: attack.brief.revision })
    const back = await watch(a)
    assert.deepEqual(back.instruction, attack.instruction)
    assert.deepEqual(back.lessonBoard, attack.lessonBoard)
    await assert.rejects(follow(attack))
    await follow(back)
    await runnerDecision(match)
    await restart()
    a = await peer('a')
    const resumed = await watch(a)
    assert.deepEqual(resumed.instruction, hq.instruction)
    assert.deepEqual(resumed.lessonBoard, hq.lessonBoard)
    assert.deepEqual(resumed.view, hq.view)
    await move(a, 'free-play')
    const free = await watch(a)
    assert.equal(free.independent, true)
    assert.equal(free.instruction, undefined)
    assert.ok(!free.openHands)
    assert.equal(free.lessonBoard, undefined)
    assert.deepEqual(free.view, withHandClosed(resumed))
    await move(a, 'continue')
    assert.deepEqual((await watch(a)).view.mission?.progress, [0])

    // Older clients requested guidance by default when starting a campaign.
    const normal = await a.send('solo', { ...setup, runId: 'second-shift-test', guided: true })
    const opening = await runnerDecision(normal)
    assert.equal(opening.brief.lesson, undefined)
    assert.equal(opening.instruction, undefined)
    assert.ok(!opening.openHands && opening.view.corp.hand.every(f => !f.id))
    await session(normal).move(a, 'mulligan')
    const next = await runnerDecision(normal)
    assert.equal(next.view.mission?.id, 'receipt')
    assert.equal(next.instruction, undefined)
  },
)

test('The standalone breaker lesson keeps its place if a discard would lose both killers', { timeout: 20000 }, async t => {
  const { peer } = await localServer(t)
  const player = await peer('a')
  const setup = { side: 'runner', runId: 'lessons', lesson: 'runnerBreakers', level: 0 }
  await assert.rejects(player.send('solo', { ...setup, chapter: 1 }), /No lesson/)
  const match = await player.send('solo', setup)
  const { watch, stamp } = session(match)
  const next = () => afterBot(() => watch(player))
  let state = await next()
  assert.equal(state.brief.lesson, 'runnerBreakers')
  assert.equal(state.brief.chapter, undefined)
  assert.equal(state.view.mission?.id, 'receipt')
  let discarded = false
  while (!state.brief.winner) {
    assert.ok(state.instruction)
    const { key, keep } = state.instruction
    if (keep) {
      const copies = (id: string) => state.view.runner.hand.filter(f => f.id === id).map(f => f.uid)
      const discard = (discards: string[]) =>
        player.send('move', { ...stamp(state), key: movePrefix.discard + key, discards })
      await assert.rejects(discard(copies('carmen')), /Keep at least one/)
      const unchanged = await watch(player)
      assert.deepEqual(unchanged.instruction, state.instruction)
      assert.deepEqual(unchanged.view, state.view)
      await discard([copies('carmen')[0], copies('unity')[0]])
      discarded = true
    } else await player.send('move', { ...stamp(state), key })
    state = await next()
  }
  assert.ok(discarded)
  assert.equal(state.brief.winner, 'runner')
})

test('An existing guided campaign resumes its script, but a practice rematch gets a fresh deal', async t => {
  const { peer, db, restart } = await localServer(t)
  let a = await peer('a')
  const setup = { side: 'corp', runId: 'lessons', level: 0 }
  await assert.rejects(a.send('solo', { ...setup, chapter: 5 }), /No lesson/)
  const match = await a.send('solo', { ...setup, chapter: 4 })
  const { watch, move } = session(match)
  await move(a, 'keep')
  const ready = await afterBot(() => watch(a))
  assert.ok(ready.instruction)

  // Before the mode split, a story save could carry the same lesson and seed.
  const record = async (id: string) =>
    JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [id])).rows[0].data)
  const saved = await record(match)
  saved.runId = 'second-shift-test'
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [match, JSON.stringify(saved)])
  await restart()
  a = await peer('a')
  const resumed = await watch(a)
  assert.equal(resumed.brief.runId, saved.runId)
  assert.ok(ready.openHands && !resumed.openHands)
  assert.deepEqual(resumed.view, withHandClosed(ready))
  assert.deepEqual(resumed.instruction, ready.instruction)

  await move(a, 'concede')
  const id = await a.send('rematch', { match })
  const again = await session(id).watch(a)
  assert.equal(again.brief.runId, 'practice')
  assert.equal(again.view.mission?.id, ready.view.mission?.id)
  assert.equal(again.brief.lesson, undefined)
  assert.equal(again.instruction, undefined)
  assert.notEqual((await record(id)).seed, saved.seed)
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
    assert.equal(eventMessage?.raw, event)
    assert.deepEqual(masked.labelMessage, { key: 'Corp decision' })
    assert.ok(!JSON.stringify(masked).includes(discard.view.actions[0].label))
    assert.match(event!, /^corp discards 1$/i)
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
    assert.deepEqual(restored.view, discard.view)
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
      assert.deepEqual((await watch(a)).view, discard.view)
    }
    await b.send('rewind', { ...stamp(await watch(b)), to: 0 })
    const offer = await watch(a)
    await a.send('answer', { ...stamp(offer), proposal: offer.rewind!.proposal, agree: true })
    assert.deepEqual((await watch(a)).view, opening.view)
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

test('a flatline victory can resume before the damage and play out again', { timeout: 15000 }, async t => {
  const { peer } = await localServer(t)
  const player = await peer('a')
  const match = await player.send('solo', { side: 'corp', chapter: 7, runId: 'lessons', level: 0 })
  const { watch, stamp, history } = session(match)
  const next = () => afterBot(() => watch(player))
  const follow = (state: Snapshot) => {
    assert.ok(state.instruction)
    return player.send('move', { ...stamp(state), key: state.instruction.key })
  }
  let state = await next(), before = state
  while (!state.brief.winner) {
    before = state
    await follow(state)
    state = await next()
  }
  assert.equal(state.brief.winner, 'corp')
  assert.equal(state.brief.reason, 'Flatline')
  const to = (await history(player)).at(-1)!.rev
  assert.equal(to, before.brief.revision)
  await player.send('rewind', { ...stamp(state), to })
  const restored = await watch(player)
  assert.equal(restored.brief.winner, undefined)
  assert.equal(restored.brief.reason, undefined)
  assert.deepEqual(restored.view, before.view)
  assert.deepEqual(restored.instruction, before.instruction)
  await follow(restored)
  assert.deepEqual((await watch(player)).view, state.view)
})

test(
  'solo rewind after defeat restores the bot observations and opening game without a proposal',
  { timeout: 10000 },
  async (t) => {
    const { peer, db } = await localServer(t)
    const a = await peer('a')
    const match = await a.send('solo', {
      side: 'corp',
      deck: decks['starter-corp'],
      enemy: 'starter-runner',
      level: 2,
    })
    const { watch, history, stamp, move } = session(match)
    const opening = await watch(a)
    const memory = async () =>
      JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data).memory
    const deal = async () => {
      await move(a, 'keep')
      return afterBot(() => watch(a))
    }
    const state = await deal(),
      before = await memory()
    assert.notDeepEqual(before, {})
    assert.equal((await history(a)).at(-1)!.label, 'Runner decision')
    await move(a, 'credit')
    await move(a, 'concede')
    const loss = await watch(a)
    assert.equal(loss.brief.winner, 'runner')
    await a.send('rewind', { ...stamp(loss), to: state.brief.revision })
    assert.deepEqual(await memory(), before)
    assert.deepEqual((await watch(a)).view, state.view)
    await a.send('rewind', { ...stamp(await watch(a)), to: 0 })
    const returned = await watch(a)
    assert.deepEqual(await memory(), {})
    assert.deepEqual(returned.view, opening.view)
    assert.deepEqual(returned.brief.score, opening.brief.score)
    assert.equal(returned.rewind, undefined)
    assert.deepEqual((await deal()).view, state.view)
  },
)

test(
  'Skirmish starts with the selected saved AI deck and rejects illegal pairings before saving a match',
  { timeout: 10000 },
  async (t) => {
    const { peer, db } = await localServer(t)
    const a = await peer('a')
    const runner = {
      ...decks.docklands,
      name: 'Long route',
      cards: { ...decks.docklands.cards, docklands_pass: 3, overclock: 2 },
    }
    const request = { side: 'corp', deck: decks.built, level: 1 }
    const match = await a.send('solo', { ...request, enemy: runner })
    const { view, opponentDecklist } = await session(match).watch(a)
    assert.deepEqual(opponentDecklist, runner.cards)
    assert.equal(view.runner.identity.id, runner.identity)
    assert.equal(view.runner.goal, 7)
    for (const enemy of [
      { ...runner, cards: { ...runner.cards, docklands_pass: 4 } },
      { ...runner, format: 'starter' },
      decks.built,
      'starter-runner',
      'unknown',
    ])
      await assert.rejects(a.send('solo', { ...request, enemy }))
    const { rows: data } = await db.query('SELECT data FROM matches')
    assert.equal(data.length, 1)
    const selected = JSON.parse(String(data[0].data)).seats.runner.deck
    assert.deepEqual(selected.cards, runner.cards)
    assert.equal(selected.name, runner.name)
    for (const level of [0, 2, adaptiveLevel]) {
      const id = await a.send('solo', { ...request, enemy: runner, level })
      assert.deepEqual((await session(id).watch(a)).opponentDecklist, runner.cards)
    }
    const worlds = await a.send('solo', { side: 'runner', deck: runner, level: 1, enemy: 'nrdb92415' })
    assert.deepEqual((await session(worlds).watch(a)).opponentDecklist, library.nrdb92415.cards)
    assert.equal(
      (await session(worlds).watch(a)).view.corp.identity.id,
      'epiphany_analytica_nations_undivided',
    )
    const lesson = await a.send('solo', { side: 'runner', chapter: 1, level: 0, enemy: 'nrdb92415' })
    assert.equal((await session(lesson).watch(a)).view.corp.identity.id, decks['starter-corp'].identity)
  },
)
