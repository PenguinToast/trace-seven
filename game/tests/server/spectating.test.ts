import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { visiblePrintings } from '../../matchPrintings.ts'
import { applyBoard, type Board } from '../../engine/playbackDelta.ts'
import type { RoomInfo, Snapshot, LogPage } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextRevision, peerSeat, session, viewingClosed, type Peer } from './testServer.ts'

type Policy = { private: boolean; spectators?: boolean; publicSpectators?: boolean; fullInfo?: boolean; publicFullInfo?: boolean }

test('only physical disclosures carry pins across transfers, access and return to hiding', () => {
  const printings = { hedge_fund: '01110', sure_gamble: '01050', matryoshka: '33094/2' }
  // Naming an arbitrary card or clicking a hint cannot probe a hidden deck.
  const guesses = {
    prompt: 'Sure Gamble',
    choices: [{ id: 'sure_gamble', source: 's', effect: 'Protection' }],
    servers: [{ id: 'hq', label: 'HQ', ice: [{ uid: 'slot' }], root: [] }],
  }
  assert.deepEqual(visiblePrintings(printings, guesses), {})
  assert.deepEqual(visiblePrintings(printings, {
    ...guesses, focus: { uid: 'access', seenId: 'hedge_fund' },
    rig: [{ uid: 'host', hosted: [{ uid: 'copy', id: 'matryoshka' }] }],
    events: [{ at: 0, kind: 'reveal', side: 'runner', ids: ['sure_gamble'] }],
  }), printings)
  assert.equal(visiblePrintings(undefined, guesses), undefined)
})
const identities = { corp: decks['starter-corp'].identity, runner: decks['starter-runner'].identity }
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

test('a move reaches both tabs of a seat and respects each spectator tab’s perspective', { timeout: 30000 }, async t => {
  const { peer, signed } = await localServer(t)
  const corp = await peer('corp'), runner = await peer('runner'), viewer = await peer('viewer')
  const secondSeat = await signed('runner', runner.cookie)
  const secondView = await signed('viewer', viewer.cookie)
  const policy = { private: true, spectators: true, fullInfo: true }
  const match = await ready(corp, runner, await create(corp, runner, policy), policy)
  const { watch, move } = session(match)
  const { watchKey, fullKey } = await watch(corp)
  await viewer.send('spectate', { match, watchKey })
  await secondView.send('spectate', { match, fullKey, perspective: 'runner' })
  const pushes = [runner, secondSeat, viewer, secondView].map(p => nextRevision(p.ws, match, 1))
  await move(corp, 'keep')
  const [seat, tab, publicBoard, coach] = await Promise.all(pushes)
  assert.deepEqual(tab, seat)
  assert.ok(seat.view.actions.some(a => a.kind === 'keep'))
  assert.equal(publicBoard.perspective, 'public')
  assert.ok(publicBoard.view.runner.hand.every(card => !card.id))
  assert.equal(coach.perspective, 'runner')
  assert.ok(coach.view.runner.hand.every(card => card.id))
  for (const board of [publicBoard, coach]) {
    assert.ok(board.view.corp.hand.every(card => !card.id))
    assert.deepEqual(board.view.actions, [])
    assert.equal(board.fullKey, undefined)
    assert.equal(board.watchKey, undefined)
  }
  await move(runner, 'keep')
  assert.ok((await watch(runner)).view.unavailable)
  const full = await secondView.send('spectate', { match, fullKey, perspective: 'runner' })
  assert.equal(full.view.unavailable, undefined)
  assert.equal(full.view.nextUnavailable, undefined)
})

test('local publication checks sessions and a changed invitation before sending private hands', { timeout: 30000 }, async t => {
  const { db, peer } = await localServer(t)
  const [corp, runner, coach, viewer] = [await peer('a'), await peer('b'), await peer('c'), await peer('d')]
  const policy = { private: true, spectators: true, fullInfo: true }
  const match = await ready(corp, runner, await create(corp, runner, policy), policy)
  const { watch, move } = session(match)
  const { fullKey } = await watch(corp)
  for (const p of [coach, viewer]) await p.send('spectate', { match, fullKey, perspective: 'omni' })
  const received: number[] = []
  for (const p of [coach, viewer]) p.ws.on('message', raw => {
    const { snapshot } = JSON.parse(raw.toString())
    if (snapshot?.brief.revision) received.push(snapshot.brief.revision)
  })

  // Revoke without an account notification. Only the other viewer gets the move.
  await db.query('DELETE FROM sessions WHERE owner=$1', [peerSeat('c').owner])
  const closed = once(coach.ws, 'close'), first = nextRevision(viewer.ws, match, 1)
  await move(corp, 'keep')
  assert.equal((await closed)[0], 4001)
  await first

  // Change the invitation after the position write, with identical revision
  // and transaction ID. Publication must reload the policy and close the feed.
  await db.query(`CREATE FUNCTION revoke_invitation() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
      UPDATE matches SET data=(data::jsonb - 'fullKey')::text;
      RETURN NEW;
    END $$;
    CREATE TRIGGER revoke_invitation AFTER INSERT ON receipts
    FOR EACH ROW EXECUTE FUNCTION revoke_invitation()`)
  const revoked = viewingClosed(viewer, match)
  await move(runner, 'keep')
  await revoked
  assert.deepEqual(received, [1])
})

test('Each player locks in public card designs at ready. Swapping sides changes only the new deal.', async t => {
  const { peer, db } = await localServer(t)
  const [a, b, guest] = [await peer('a'), await peer('b'), await peer('c')]
  const policy = { private: true, spectators: true, fullInfo: true }
  const room = await create(a, b, policy)
  const setup = { room, ready: true, ...policy }
  const original = { corp: 'Orbit', runner: 'Koi' }
  await assert.rejects(a.send('ready', { ...setup, cardBack: 'https://example.org/custom.webp' }), /card back/)
  const corp = { hedge_fund: 'Bull market', sure_gamble: 'Chip toss', superdeep_borehole: 'Molten core',
    vulture_fund: 'Carrion wings', end_of_the_line: 'Polar night' }
  const runner = { hedge_fund: 'Vault lock', sure_gamble: 'High cards', creative_commission: 'Spray paint',
    wildcat_strike: 'Picket line', jeitinho: 'Switchblade', chastushka: 'Shattered glass' }
  // Publish choices even for the opposite side or an asset absent from the deck.
  const cardAnimations = { corp, runner }
  const corpPins = { hedge_fund: '01110' }, runnerPins = { sure_gamble: '01050' }
  await db.query(`INSERT INTO player_rewards VALUES
    ($1,'bull_run'),($1,'all_in'),($1,'rock_bottom'),($1,'junk_bonds'),($1,'cold_calculation'),
    ($2,'triple_lock'),($2,'full_house'),($2,'full_palette'),($2,'nothing_to_lose'),($2,'hat_trick'),($2,'burn_after_reading')`,
  [peerSeat('a').owner, peerSeat('b').owner])
  const ready = { ...setup, cardBack: 'Orbit', printings: { ...corpPins, sure_gamble: '30030' } }
  await assert.rejects(a.send('ready', { ...ready, printings: { hedge_fund: '01050' } }), /artwork/)
  await assert.rejects(a.send('ready', { ...ready, cardAnimations: { ...corp, hidden: 'Chip toss' } }), /card animation/)
  await a.send('ready', { ...ready, cardAnimations: runner })
  assert.equal((await b.send('inspect', { room })).seats.corp.cardAnimations, undefined)
  await a.send('ready', { ...ready, cardAnimations: corp })
  await assert.rejects(a.send('ready', { ...ready, cardAnimations: corp }), /already ready/)
  assert.deepEqual((await b.send('inspect', { room })).seats.corp.cardAnimations, corp)
  assert.equal((await b.send('inspect', { room })).seats.corp.cardBack, 'Orbit')
  assert.deepEqual((await a.send('inspect', { room })).readyPrintings, corpPins)
  assert.equal((await b.send('inspect', { room })).readyPrintings, undefined)
  await b.send('ready', { ...setup, side: 'corp', cardBack: 'Koi', cardAnimations: runner,
    printings: { ...runnerPins, hedge_fund: '30075', matryoshka: '33094/2' } })
  const { match } = await a.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  const first = await watch(a)
  assert.deepEqual(first.cardBacks, original)
  assert.deepEqual(first.cardAnimations, cardAnimations)
  const both = { ...corpPins, ...runnerPins }
  const stored = JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data)
  assert.deepEqual(stored.printings, both)
  assert.equal(stored.seats.runner.printings, undefined)
  assert.deepEqual(first.printings, corpPins)
  assert.deepEqual((await watch(b)).printings, runnerPins)
  assert.equal(first.brief.identityPrintings, undefined)
  assert.deepEqual((await watch(b)).cardBacks, original)
  for (const perspective of ['public', 'corp', 'runner', 'omni']) {
    const snap = await guest.send('spectate', { match, perspective, fullKey: first.fullKey })
    assert.deepEqual(snap.cardBacks, original)
    assert.deepEqual(snap.cardAnimations, cardAnimations)
    assert.deepEqual(snap.printings, perspective === 'corp' ? corpPins :
      perspective === 'runner' ? runnerPins : perspective === 'omni' ? both : {})
  }
  await move(a, 'keep')
  await move(b, 'keep')
  await move(a, 'credit')
  await move(a, 'undo')
  const afterUndo = await watch(b)
  assert.deepEqual(afterUndo.cardBacks, original)
  assert.deepEqual(afterUndo.cardAnimations, cardAnimations)
  assert.deepEqual(afterUndo.printings, runnerPins)
  await move(a, 'concede')
  for (const player of [a, b]) await player.send('swapRematch', stamp(await watch(player)))
  assert.equal((await a.send('inspect', { room })).seats.runner.cardAnimations, undefined)
  await a.send('ready', { ...setup, cardBack: 'Trace', cardAnimations: corp })
  await b.send('ready', { ...setup, cardBack: 'Koi' })
  const next = await a.send('inspect', { room })
  const swapped = await session(next.match).watch(a)
  assert.deepEqual(swapped.cardBacks, { corp: 'Koi', runner: 'Trace' })
  assert.deepEqual(swapped.cardAnimations, { runner: corp })
  assert.deepEqual(swapped.printings, {})
  const replay = await b.send('replay', { match, perspective: 'runner' })
  assert.deepEqual(replay.cardBacks, original)
  assert.deepEqual(replay.cardAnimations, cardAnimations)
})

test('legacy public rooms offer public viewing with consent and follow only the current branch', { timeout: 30000 }, async t => {
  const { peer } = await localServer(t)
  const [corp, runner, viewer] = [await peer('a'), await peer('b'), await peer('c')]
  const policy = { private: false, spectators: true }
  const room = await create(corp, runner, { private: false, spectators: false })
  const listed = (): RoomInfo => viewer.lobby().rooms[0]
  assert.equal((await viewer.send('inspect', { room })).spectators, true)
  assert.equal(listed().status, 'preparing')
  assert.deepEqual(listed().identities, identities)
  assert.equal(listed().match, undefined)
  await assert.rejects(runner.send('ready', { room, ready: true }), /spectator/i)
  const match = await ready(corp, runner, room, policy)
  const { watch, move, stamp } = session(match)
  const v: Snapshot = await viewer.send('spectate', { match })
  assert.equal(listed().id, room)
  assert.equal(listed().status, 'playing')
  assert.deepEqual(listed().identities, (await watch(corp)).brief.identities)
  assert.deepEqual((await viewer.send('inspect', { room })).identities, identities)
  assert.equal(listed().match, match)
  assert.equal(v.perspective, 'public')
  assert.equal((await watch(corp)).canCloseViewing, false)
  for (const side of ['corp', 'runner'] as const) assert.ok(v.view[side].hand.every(f => !f.id))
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
  const messages = await viewer.send('spectatorLog', { ...stamp(before), perspective: 'public', structured: true })
  assert.deepEqual(messages, before.view.logMessages)
  const details = { ...stamp(before), perspective: 'public', details: true }
  const page: LogPage = await viewer.send('spectatorLog', details)
  assert.deepEqual(page.steps.map(s => s.step), [0, 1, 2, 3])
  let board: Board | undefined
  for (const step of page.steps) {
    board = applyBoard(board, step.board)
    assert.doesNotMatch(JSON.stringify(board), /"(?:actions|choices|deckOrder|decklist|prompt|prepare|prepared|focus)":/)
    for (const side of ['corp', 'runner']) assert.ok((board[side] as Snapshot['view']['corp']).hand.every(f => !f.id))
  }
  await assert.rejects(viewer.send('spectatorLog', { ...details, perspective: 'omni' }), /live board/)
  await assert.rejects(viewer.send('spectatorLog', { ...details, after: -2 }))
  const rewound = nextRevision(viewer.ws, match, 4)
  await move(corp, 'undo')
  const after = await rewound
  assert.equal(after.brief.branch, 1)
  assert.equal(after.step, 2)
  await assert.rejects(log(before), /rewound/i)
  await assert.rejects(viewer.send('spectatorLog', details), /rewound/i)
  const rewoundPage: LogPage = await viewer.send('spectatorLog', { ...details, ...stamp(after) })
  assert.deepEqual(rewoundPage.steps.map(s => s.step), [0, 1, 2])
  assert.ok(!(await log(after)).includes('corp gains 1 credit'))
  await viewer.send('unfollow', { match })
  await assert.rejects(log(after))
  assert.equal((await viewer.send('spectate', { match })).brief.branch, 1)
})

test('public viewing chosen independently of public seats can be closed without closing the seats', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('corp'), runner = await peer('runner'), viewer = await peer('viewer')
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: false, spectators: 'public' })
  await runner.send('join', { room, side: 'runner' })
  const match = await ready(corp, runner, room, { private: false, spectators: true })
  const { move, watch, stamp } = session(match)
  assert.equal((await watch(corp)).canCloseViewing, true)
  await viewer.send('spectate', { match })
  const revoked = viewingClosed(viewer, match)
  await corp.send('closeViewing', { match, scope: 'all' })
  await revoked
  await assert.rejects(viewer.send('spectate', { match }))
  await move(corp, 'concede')
  for (const p of [corp, runner]) await p.send('rematch', stamp(await watch(p)))
  const waiting = await viewer.send('inspect', { room })
  assert.equal(waiting.private, false)
  assert.equal(waiting.viewing, 'off')
})

test('invite-only seats can publish a redacted board by consent, renew it and revoke it', { timeout: 30000 }, async t => {
  const { peer, db } = await localServer(t)
  const [corp, runner, viewer] = [await peer('a'), await peer('b'), await peer('c')]
  const policy = { private: true, spectators: true, publicSpectators: true, fullInfo: true }
  const setup = { format: 'starter', side: 'corp', title: 'Invitational', ...policy }
  await assert.rejects(corp.send('room', { ...setup, spectators: false }))
  await assert.rejects(corp.send('room', { ...setup, private: false }))
  const room = await corp.send('room', setup)
  await viewer.send('followLobby', { watch: true })
  const entry = {
    id: viewer.lobby().rooms[0].id, title: setup.title, format: setup.format, private: true, seats: {}, identities,
    viewing: 'off', fullInfo: false, publicFullInfo: false, allowSpectatorChat: false,
  }
  const listed = { ...entry, viewing: 'public', spectators: true, publicSpectators: true, allowSpectatorChat: true, fullInfo: true }
  const opened = await corp.send('inspect', { room })
  assert.deepEqual(viewer.lobby().rooms, [{ ...listed, lastActiveAt: opened.lastActiveAt, status: 'open', identities: { corp: identities.corp } }])
  await assert.rejects(viewer.send('join', { room: entry.id, side: 'runner' }))
  assert.equal((await runner.send('inspect', { room })).publicSpectators, true)
  await runner.send('join', { room, side: 'runner' })
  const request = { room, ready: true, spectators: true, fullInfo: true }
  await assert.rejects(corp.send('ready', request), /public spectators/)
  await assert.rejects(runner.send('ready', { ...request, publicSpectators: true, fullInfo: false }), /full-information/)

  // An older replica might have marked a seat ready for invitation links only.
  const store = matchStore(db)
  const old = await store.get('rooms', room)
  Object.assign(old.seats.corp!, { ready: true, viewingConsent: 'full' })
  await store.saveRoom(old)
  await assert.rejects(runner.send('ready', { ...request, publicSpectators: true }), /opponent must review/)
  const match = await ready(corp, runner, room, policy)
  const { watch } = session(match)
  const seat = await watch(corp)
  assert.equal(seat.viewing, 'public')
  assert.equal(seat.canCloseViewing, true)
  assert.equal(seat.watchKey, undefined)
  assert.ok(seat.fullKey)
  await corp.send('chat', { match, text: 'Welcome to the table' })
  await assert.rejects(viewer.send('inspect', { room: entry.id }))
  const activity = async () => (await corp.send('inspect', { room })).lastActiveAt
  assert.deepEqual(viewer.lobby().rooms, [{ ...listed, status: 'playing', match, lastActiveAt: await activity() }])
  const board: Snapshot = await viewer.send('spectate', { match })
  assert.equal(board.perspective, 'public')
  for (const side of ['corp', 'runner'] as const) assert.ok(board.view[side].hand.every(f => !f.id))
  assert.equal(board.chat?.[0].text, 'Welcome to the table')
  for (const secret of [room, seat.fullKey]) assert.ok(!JSON.stringify(board).includes(secret))
  await assert.rejects(viewer.send('spectate', { match, perspective: 'omni' }))
  const full = { match, perspective: 'omni', fullKey: seat.fullKey }
  assert.equal((await viewer.send('spectate', full)).perspective, 'omni')
  const revoked = viewingClosed(viewer, match)
  await runner.send('closeViewing', { match, scope: 'full' })
  await revoked
  await assert.rejects(viewer.send('spectate', full))
  assert.equal((await viewer.send('spectate', { match })).perspective, 'public')

  async function rematch(id: string) {
    const { move, watch, stamp } = session(id)
    await move(corp, 'concede')
    for (const p of [corp, runner]) await p.send('rematch', stamp(await watch(p)))
  }
  await rematch(match)
  await assert.rejects(corp.send('ready', request), /public spectators/)
  const renewed = await corp.send('inspect', { room })
  assert.ok(renewed.lastActiveAt >= opened.lastActiveAt)
  assert.deepEqual(viewer.lobby().rooms, [{ ...listed, lastActiveAt: renewed.lastActiveAt, status: 'preparing', fullInfo: false }])
  const next = await ready(corp, runner, room, { ...policy, fullInfo: false })
  assert.equal((await session(next).watch(runner)).fullKey, undefined)
  await viewer.send('spectate', { match: next })
  const ended = viewingClosed(viewer, next)
  await corp.send('closeViewing', { match: next, scope: 'all' })
  await ended
  await assert.rejects(viewer.send('spectate', { match: next }))
  assert.deepEqual(viewer.lobby().rooms, [{ ...entry, status: 'playing', lastActiveAt: await activity() }])
  await rematch(next)
  const last = await ready(corp, runner, room, { private: true })
  await assert.rejects(viewer.send('spectate', { match: last }))
  assert.deepEqual(viewer.lobby().rooms, [{ ...entry, status: 'playing', lastActiveAt: await activity() }])
})

test('public full information requires both seats and can be revoked without interrupting redacted viewers',
  { timeout: 30000 }, async t => {
    const { left, right, db } = await accountNodes(t)
    const corp = await left.peer('North'), runner = await left.peer('South')
    const policy = { private: true, spectators: true, publicSpectators: true, fullInfo: true, publicFullInfo: true }
    const setup = { format: 'starter', side: 'corp', ...policy }
    await assert.rejects(corp.send('room', { ...setup, publicSpectators: false }))
    await assert.rejects(corp.send('room', { ...setup, fullInfo: false }))
    const room = await create(corp, runner, policy)
    const request = { room, ready: true, ...policy }
    for (const p of [corp, runner]) {
      await assert.rejects(p.send('ready', { ...request, publicFullInfo: undefined }), /public full-information/)
      await assert.rejects(p.send('ready', { ...request, fullInfo: false }), /public full-information/)
    }
    // Consent to a private full-info link cannot be reused to publish hands to the lobby.
    const store = matchStore(db)
    const waiting = await store.get('rooms', room)
    Object.assign(waiting.seats.corp!, { ready: true, viewingConsent: 'publicFull' })
    await store.saveRoom(waiting)
    await assert.rejects(runner.send('ready', request), /opponent must review/)
    const match = await ready(corp, runner, room, policy)
    const { watch, stamp, move } = session(match)
    const seat = await watch(corp)
    assert.ok(seat.fullKey)
    const viewer = await right.peer('Observer'), coach = await right.peer('Coach')
    const standard: Snapshot = await viewer.send('spectate', { match })
    const listed: RoomInfo = viewer.lobby().rooms[0]
    assert.equal(listed.match, match)
    assert.deepEqual(listed.seats, {})
    for (const info of [listed, seat, standard]) {
      assert.equal(info.private, true)
      assert.equal(info.viewing, 'public')
      assert.equal(info.fullInfo, true)
      assert.equal(info.publicFullInfo, true)
    }
    assert.equal(standard.perspective, 'public')
    for (const side of ['corp', 'runner'] as const) assert.ok(standard.view[side].hand.every(f => !f.id))
    for (const secret of [room, seat.fullKey]) assert.ok(!JSON.stringify([listed, standard]).includes(secret))
    for (const perspective of ['public', 'corp', 'runner', 'omni'] as const) {
      const snap: Snapshot = await coach.send('spectate', { match, perspective })
      assert.equal(snap.perspective, perspective)
      assert.deepEqual(snap.view.actions, [])
      for (const side of ['corp', 'runner'] as const) {
        assert.ok(snap.view[side].hand.every(f => !!f.id === (perspective === side || perspective === 'omni')))
        assert.equal(!!snap.view[side].deckOrder, perspective === 'omni')
      }
      for (const secret of [room, seat.fullKey]) assert.ok(!JSON.stringify(snap).includes(secret))
      if (perspective === 'omni') assert.deepEqual(await coach.send('spectatorLog', { ...stamp(snap), perspective }), snap.view.log)
    }
    const kicked = viewingClosed(coach, match)
    const refresh = nextRevision(viewer.ws, match, standard.brief.revision)
    await runner.send('closeViewing', { match, scope: 'full' })
    await kicked
    const redacted = await refresh
    assert.equal(redacted.perspective, 'public')
    for (const info of [redacted, viewer.lobby().rooms[0]]) {
      assert.equal(info.viewing, 'public')
      assert.equal(info.fullInfo, false)
      assert.equal(info.publicFullInfo, false)
    }
    await assert.rejects(coach.send('spectatorLog', { ...stamp(standard), perspective: 'omni' }), /live board/)
    for (const fullKey of [undefined, seat.fullKey])
      await assert.rejects(coach.send('spectate', { match, perspective: 'omni', fullKey }), /unavailable/)
    assert.equal((await coach.send('spectate', { match })).perspective, 'public')
    const continued = nextRevision(viewer.ws, match, 1)
    await move(corp, 'concede')
    assert.equal((await continued).perspective, 'public')
    for (const p of [corp, runner]) await p.send('rematch', stamp(await watch(p)))
    const next = await ready(corp, runner, room, { ...policy, fullInfo: false, publicFullInfo: false })
    assert.equal((await session(next).watch(runner)).fullKey, undefined)
    await assert.rejects(coach.send('spectate', { match: next, perspective: 'omni' }), /unavailable/)
    assert.equal((await viewer.send('spectate', { match: next })).publicFullInfo, false)
  })

test('private watch access is independent of the match ID and replay link', async t => {
  const { db, peer } = await localServer(t)
  const corp = await peer('North'), runner = await peer('South'), viewer = await peer('Observer')
  const policy = { private: true, spectators: true }
  const room = await create(corp, runner, policy)
  const match = await ready(corp, runner, room, policy)
  const { watch, stamp, move } = session(match)
  const { watchKey, viewing, canCloseViewing } = await watch(corp)
  assert.equal(viewing, 'invite')
  assert.equal(canCloseViewing, true)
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

  // A retained subscription still needs a valid key on every log read and board update.
  const store = matchStore(db)
  const game = await store.get('matches', match)
  game.watchKey = 'changed'
  await store.save(game)
  await assert.rejects(viewer.send('spectatorLog', log), /live board/)
  delete game.watchKey
  await store.save(game)
  await assert.rejects(viewer.send('spectate', { match }), /unavailable/i)
})

test('a private full-information link authorizes each perspective of one match only', { timeout: 30000 }, async t => {
  const { peer } = await localServer(t)
  const [corp, runner, viewer] = [await peer('a'), await peer('b'), await peer('c')]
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
  await runner.send('chat', { match, text: 'Hello everyone' })
  const inspect = await viewer.send('inspect', { room })
  assert.equal(inspect.match, match)
  assert.ok(!JSON.stringify(inspect).includes(fullKey))
  const listing = viewer.lobby().rooms[0]
  assert.deepEqual(listing, {
    id: listing.id, title: inspect.title, format: 'starter', private: true, status: 'playing', seats: {}, identities,
    lastActiveAt: inspect.lastActiveAt,
    viewing: 'invite', fullInfo: true, publicFullInfo: false, allowSpectatorChat: true,
  })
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
    assert.equal(v.chat?.[0].text, 'Hello everyone')
    for (const secret of [room, fullKey, watchKey]) assert.ok(!JSON.stringify(v).includes(secret))
    assert.deepEqual(await viewer.send('spectatorLog', { ...stamp(v), perspective }), v.view.log)
  }
  const done = nextRevision(viewer.ws, match, 1)
  await move(corp, 'concede')
  const result = await done
  assert.deepEqual(viewer.lobby().rooms, [])
  assert.equal(result.view.winner, 'runner')
  assert.equal(result.perspective, 'public')
  const ended = viewingClosed(viewer, match)
  for (const seat of [corp, runner]) await seat.send('rematch', stamp(result))
  await ended
  await assert.rejects(viewer.send('spectate', { match, fullKey, perspective: 'omni' }))
  const next = await ready(corp, runner, room, policy)
  const nextKey = (await session(next).watch(runner)).fullKey
  assert.ok(nextKey && nextKey !== fullKey)
  await assert.rejects(viewer.send('spectate', { match: next, fullKey, perspective: 'omni' }))
  await assert.rejects(viewer.send('spectate', { match: next, watchKey }))
  assert.deepEqual(viewer.lobby().rooms, [listing])
  const viewerClosed = viewingClosed(viewer, next)
  await viewer.send('spectate', { match: next, fullKey: nextKey, perspective: 'omni' })
  await corp.send('closeViewing', { match: next, scope: 'all' })
  await viewerClosed
  await assert.rejects(viewer.send('spectate', { match: next, fullKey: nextKey, perspective: 'omni' }))
})

test('a spectator-only replica isolates per-socket views and honors revocation by either seat', { timeout: 45000 }, async t => {
  const { left, right } = await accountNodes(t)
  const corp = await left.peer('corp_player')
  const runner = await left.peer('runner_player')
  const viewer = await right.peer('observer')
  const coach = await right.signed('observer', viewer.cookie)
  const policy = { private: false, spectators: true, fullInfo: true }
  const room = await create(corp, runner, { private: false, fullInfo: true })
  await assert.rejects(corp.send('ready', { room, ready: true, spectators: true }), /full/i)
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

  const coachClosed = viewingClosed(coach, match)
  await runner.send('closeViewing', { match, scope: 'full' })
  await coachClosed
  assert.equal((await watch(corp)).fullKey, undefined)
  await assert.rejects(coach.send('spectatorLog', { ...stamp(trusted), perspective: 'omni' }))
  await assert.rejects(coach.send('spectate', full))
  const continued = nextRevision(viewer.ws, match, 2)
  await move(runner, 'keep')
  assert.equal((await continued).perspective, 'public')

  await assert.rejects(corp.send('closeViewing', { match, scope: 'all' }), /public/i)
  assert.ok(viewer.lobby().rooms.some((r: RoomInfo) => r.match === match))
  const stillPublic = nextRevision(viewer.ws, match, 3)
  await move(corp, 'credit')
  assert.equal((await stillPublic).perspective, 'public')
})
