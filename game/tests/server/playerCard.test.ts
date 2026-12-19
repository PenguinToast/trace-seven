import assert from 'node:assert/strict'
import { test } from 'node:test'
import { privateProfile, type OwnPlayerCard, type PlayerPrivacy } from '../../playerCard.ts'
import type { MatchHistoryPage, RoomInfo } from '../../protocol.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, nextPush, peerSeat, session } from './testServer.ts'

test('profile links are opt-in, revision guarded, independent of account saves and revocable across audiences', async t => {
  const { peer, db, browserGuest } = await localServer(t)
  const host = await peer('Nightjar'), other = await peer('Rival'), guest = await browserGuest('', 'a')
  const owner = peerSeat('Nightjar').owner
  const room = await host.send('room', { format: 'starter', side: 'runner', private: false })
  const inspect = async () => (await other.send('inspect', { room })).seats.runner
  const lobbyKey = async () => (await inspect()).profileKey
  const card = (): Promise<OwnPlayerCard> => host.send('playerCard')
  const save = (privacy: PlayerPrivacy, revision: number, rotate = false) => host.send('setPlayerPrivacy', { privacy, revision, rotate })
  const visit = (key?: string) => guest.send('visitPlayerCard', { key, owner, name: 'Nightjar' })

  assert.deepEqual((await card()).privacy, privateProfile)
  assert.equal(await lobbyKey(), undefined)
  assert.equal(await visit(), null)
  for (const op of ['playerCard', 'previewPlayerCard', 'setPlayerPrivacy']) await assert.rejects(guest.send(op, { owner }), /Sign in/)
  const privacy = { ...privateProfile, audience: 'public' } as const
  assert.equal((await other.send('previewPlayerCard', { owner, privacy })).name, 'Rival')
  assert.equal((await other.send('playerCard', { owner })).name, 'Rival')
  await assert.rejects(host.send('setPlayerPrivacy', { privacy: { ...privacy, multi: 'false' }, revision: 0 }), /Invalid request/)
  assert.equal(await save(privacy, 0), 1)
  await assert.rejects(save(privateProfile, 0), /changed/)
  const key = (await card()).key!
  assert.ok(key)
  assert.equal(await lobbyKey(), key)
  assert.equal((await inspect()).portrait, 'Koi')
  const listing = other.lobby().rooms[0].seats.runner
  assert.equal(listing.profileKey, key)
  assert.equal(listing.portrait, undefined)
  assert.deepEqual(await visit(key), { name: 'Nightjar', art: { portrait: 'Koi', banner: 'Dusk' } })

  const unlisted = { ...privacy, audience: 'link' } as const
  await save(unlisted, 1)
  assert.equal(await lobbyKey(), undefined)
  assert.equal(await visit(key), null)
  const link = (await card()).key!
  await db.query('UPDATE accounts SET profile=$2 WHERE owner=$1',
    [owner, { privacy, playmat: 'Station One', portrait: 'Orbit', banner: 'Heinlein' }])
  assert.equal(await lobbyKey(), undefined)
  assert.equal((await inspect()).portrait, 'Orbit')
  assert.deepEqual(await visit(link), { name: 'Nightjar', art: { portrait: 'Orbit', banner: 'Heinlein' } })
  await save(unlisted, 2, true)
  assert.equal(await visit(link), null)
  const rotated = (await card()).key!
  assert.ok(await visit(rotated))
  await save(privateProfile, 3)
  assert.equal(await visit(rotated), null)
  assert.equal((await card()).key, undefined)
  await assert.rejects(save(privacy, 3), /changed/)
})

test('waiting room portraits follow the account through seat and artwork changes without exposing its private profile', { timeout: 20_000 }, async t => {
  const { peer, db, url } = await localServer(t)
  const host = await peer('Pilot'), rival = await peer('Rival'), visitor = await peer('Visitor')
  await db.query('UPDATE accounts SET profile=$2 WHERE owner=$1', [peerSeat('Pilot').owner, { portrait: '/unknown' }])
  const room = await host.send('room', { format: 'starter', side: 'runner', private: true })
  const invite: RoomInfo = await visitor.send('inspect', { room, watch: true })
  assert.equal(invite.seats.runner?.portrait, 'Koi')
  const listing = visitor.lobby().rooms[0]
  assert.deepEqual(listing.seats, {})
  await assert.rejects(rival.send('inspect', { room: listing.id, watch: true }))

  await host.send('switch', { room })
  await rival.send('join', { room, side: 'runner' })
  await host.send('ready', { room, ready: true, portrait: 'Orbit' })
  assert.equal((await rival.send('inspect', { room })).seats.corp.portrait, 'Koi')
  const seated = nextPush(rival.ws, ({ rooms }) => rooms?.find(r => r.seats.corp?.portrait === 'Noise'))
  const inspected = nextPush(visitor.ws, ({ roomPreview }) =>
    roomPreview?.value?.seats.corp?.portrait === 'Noise' ? roomPreview.value : undefined)
  const response = await fetch(url() + '/api/profile', {
    method: 'POST', headers: { origin: url(), cookie: host.cookie, 'Content-Type': 'application/json' },
    body: JSON.stringify({ user: 'Pilot', version: 1, data: { portrait: 'Noise', banner: 'Heinlein' } }),
  })
  assert.equal(response.status, 200)
  for (const info of await Promise.all([seated, inspected])) {
    assert.equal(info.id, room)
    assert.equal(info.seats.corp?.ready, true)
    assert.equal(info.seats.corp?.profileKey, undefined)
    assert.equal(info.seats.runner?.portrait, 'Koi')
    assert.doesNotMatch(JSON.stringify(info.seats), /Heinlein|owner|banner/)
  }
  assert.deepEqual(visitor.lobby().rooms[0].seats, {})

  const ended = nextPush(visitor.ws, e => e.roomPreview)
  await rival.send('ready', { room, ready: true })
  assert.deepEqual(await ended, { id: room })
  await assert.rejects(visitor.send('inspect', { room }), /Table unavailable/)
  const playing: RoomInfo = await rival.send('inspect', { room })
  assert.ok(playing.match)
  assert.doesNotMatch(JSON.stringify(playing.seats), /portrait/)
  const { rows } = await db.query('SELECT data FROM matches WHERE id=$1', [playing.match])
  assert.doesNotMatch(JSON.stringify(JSON.parse(rows[0].data).seats), /portrait/)
})

test('live boards share portraits only with seats and authorized spectators, across replicas and reconnects', { timeout: 20_000 }, async t => {
  const { left, right, a } = await accountNodes(t)
  const corp = await left.peer('Pilot'), runner = await left.peer('Rival')
  await corp.send('setPlayerPrivacy', { revision: 0, privacy: { ...privateProfile, audience: 'link' } })
  const { key } = await corp.send('playerCard')
  const save = async (version: number, portrait: string) => {
    const reply = await a('profile', { user: 'Pilot', version, data: { portrait } }, corp.cookie)
    assert.equal(reply.status, 200)
  }
  await save(1, 'Noise')
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true, spectators: true })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true, spectators: true })
  const { match } = await runner.send('inspect', { room })
  const { watch, move } = session(match)
  const host = await watch(corp)
  const visitor = await right.peer('Visitor')
  await assert.rejects(watch(visitor), /Table unavailable/)
  await assert.rejects(visitor.send('spectate', { match }), /unavailable/)
  const board = await visitor.send('spectate', { match, watchKey: host.watchKey })
  for (const state of [host, board, await watch(runner)]) {
    assert.deepEqual(state.portraits, { corp: 'Noise', runner: 'Koi' })
    assert(!JSON.stringify(state).includes(key))
  }

  const updates = [runner, visitor].map(p => nextPush(p.ws, ({ snapshot }) =>
    snapshot?.portraits?.corp === 'Director Haas' ? snapshot : undefined))
  await save(2, 'Director Haas')
  for (const change of await Promise.all(updates)) {
    assert.deepEqual(change.portraits, { corp: 'Director Haas', runner: 'Koi' })
    assert.equal(change.brief.revision, host.brief.revision)
  }
  const resumed = await watch(await right.peer('Rival'))
  assert.deepEqual(resumed.portraits, { corp: 'Director Haas', runner: 'Koi' })
  await move(corp, 'concede')
  assert.equal((await watch(runner)).portraits, undefined)
  const replay = await runner.send('replay', { match, perspective: 'runner' })
  assert.doesNotMatch(JSON.stringify(replay), /"portraits?":/)
})

test('card records use finished branches and seat totals; visitors only get explicitly selected aggregates', async t => {
  const { peer, db } = await localServer(t)
  const host = await peer('Nightjar'), visitor = await peer('GuestViewer')
  const runner = peerSeat('Nightjar'), corp = peerSeat('HiddenOpponent')
  const full = { corp: { spent: 999 }, runner: { spent: 15, agendas: 3, basicCredit: 0 }, successfulRuns: 2, runs: 5, fired: 99, broken: 7 }
  async function add(at: number, patch: object) {
    const m = {
      id: 'secret-match-' + at, at, title: 'secret-table', room: 'secret-room', seats: { runner, corp },
      winner: 'runner', winCondition: 'points', identities: { runner: 'own-id', corp: 'secret-id' },
      revision: 10, branch: 0, scorecards: { branch: 0, runner: full }, shares: [], votes: [], ...patch,
    }
    await db.query('INSERT INTO matches(id,c,r,data) VALUES ($1,$2,$3,$4)', [m.id, m.seats.corp.owner, runner.owner, m])
  }
  await add(1, { branch: 1 }) // Saved totals on the old branch no longer count.
  await add(2, { replayExpired: true, seats: { runner, corp: { ...corp, name: 'EarlierName' } } })
  await add(3, { scorecards: { branch: 0, runner: { corp: {}, runner: { basicCredit: 4 } } } })
  await add(4, { winner: 'corp', winCondition: undefined, reason: 'secret legacy caption' })
  await add(5, { winner: undefined })
  await add(6, { room: undefined, seats: { runner, corp: { ...corp, owner: 'AI' } } })
  const edition = { title: 'Public title', art: 'identity', side: 'runner', difficulty: 2, moves: ['secret solution'] }
  await db.query(`INSERT INTO puzzle_drafts(id,owner,definition,edition,published,published_at,link_key)
    VALUES ('draft',$1,'{"title":"secret edit"}','public-edition',$2,now(),NULL),
           ('other',$1,'{}','secret-edition',$2,now(),'invite-only')`, [runner.owner, edition])
  const mine: OwnPlayerCard = await host.send('playerCard')
  const record = mine.multi!.runner
  assert.equal(record.games, 4)
  assert.equal(record.wins, 3)
  assert.equal(mine.skirmish!.both.games, 1)
  assert.equal(record.totals!.games, 3)
  assert.deepEqual(record.totals!.values, { agendas: 6, spent: 30, basicCredit: 4, runs: 10, successfulRuns: 4, broken: 14 })
  assert.equal(record.totals!.coverage.spent, 2)
  assert.equal(record.totals!.coverage.basicCredit, 3)
  assert.deepEqual(record.gamesRecent![0].vs, { games: 4, wins: 3 })

  const privacy = { ...privateProfile, audience: 'public', multi: true, created: true, totals: true, recent: true }
  const preview = await host.send('previewPlayerCard', { privacy })
  assert.equal((await host.send('playerCard')).key, undefined)
  await host.send('setPlayerPrivacy', { privacy, revision: 0 })
  const { key } = await host.send('playerCard')
  const visit = () => visitor.send('visitPlayerCard', { key, privacy: { ...privacy, identities: true, solo: true } })
  const publicCard = await visit()
  assert.deepEqual(publicCard, preview)
  assert.deepEqual(Object.keys(publicCard).sort(), ['art', 'created', 'multi', 'name'])
  assert.deepEqual(publicCard.multi.recent, [
    { side: 'runner', won: false }, { side: 'runner', won: true, finish: 'points' }, { side: 'runner', won: true, finish: 'points' },
  ])
  assert.equal(publicCard.created[0].title, 'Public title')
  assert.doesNotMatch(JSON.stringify(publicCard), /secret|own-id|HiddenOpponent|EarlierName|gamesRecent|999/)
  await host.send('setPlayerPrivacy', { privacy: { ...privacy, identities: true, recent: false, totals: false, solo: true }, revision: 1 })
  await db.query("UPDATE puzzle_drafts SET link_key='no-longer-public' WHERE id='draft'")
  const narrowed = await visit()
  assert.deepEqual(narrowed.created, [])
  assert.equal(narrowed.multi.identities[0].id, 'own-id')
  assert.doesNotMatch(JSON.stringify(narrowed), /recent|totals|daily|secret|HiddenOpponent/i)

  await add(7, { winner: 'draw', winCondition: 'simultaneousPoints' })
  const opponent = await peer('HiddenOpponent')
  for (const [viewer, wins] of [[host, 3], [opponent, 1]] as const) {
    const card: OwnPlayerCard = await viewer.send('playerCard')
    const both = card.multi!.both
    assert.equal(both.games, 5)
    assert.equal(both.draws, 1)
    assert.equal(both.wins, wins)
    assert.equal(both.gamesRecent![0].brief.winner, 'draw')
    assert.deepEqual(both.gamesRecent![0].vs, { games: 5, wins, draws: 1 })
  }
})

test('history and owner recents resolve only current public links, even after a rename and replay expiry', async t => {
  const { peer, db } = await localServer(t)
  const host = await peer('Nightjar'), opponent = await peer('NewName'), namesake = await peer('OldName')
  const runner = peerSeat('Nightjar'), corp = { ...peerSeat('NewName'), name: 'OldName' }
  const m = {
    id: 'expired', at: 1, title: 'Archived table', room: 'gone', seats: { runner, corp },
    winner: 'runner', replayExpired: true, identities: { runner: 'own-id', corp: 'other-id' },
    revision: 10, branch: 0, shares: [], votes: [],
  }
  await db.query('INSERT INTO matches(id,c,r,data) VALUES ($1,$2,$3,$4)', [m.id, corp.owner, runner.owner, m])
  const privacy = { ...privateProfile, audience: 'public', multi: true, recent: true, identities: true }
  await namesake.send('setPlayerPrivacy', { privacy, revision: 0 })
  await host.send('setPlayerPrivacy', { privacy, revision: 0 })

  async function checkLinks(key?: string) {
    const history: MatchHistoryPage = await host.send('matchHistory', { query: 'OldName', status: 2, page: 0 })
    const card: OwnPlayerCard = await host.send('playerCard')
    const { both, runner, identities } = card.multi!
    for (const game of [history.games[0], ...[both, runner, identities![0]].map(r => r.gamesRecent![0].brief)]) {
      assert.equal(game.opponent?.name, 'OldName')
      assert.equal(game.opponent?.profileKey, key)
      assert(!JSON.stringify(game).includes(corp.owner))
    }
    return card
  }
  await checkLinks()
  await opponent.send('setPlayerPrivacy', { privacy, revision: 0 })
  const { key } = await opponent.send('playerCard')
  assert.ok(key)
  const card = await checkLinks(key)
  const visitor = await namesake.send('visitPlayerCard', { key: card.key })
  assert(!JSON.stringify(visitor).includes(key))
  assert.deepEqual(visitor.multi.recent, [{ side: 'runner', won: true }])
  await opponent.send('setPlayerPrivacy', { privacy, revision: 1, rotate: true })
  const rotated = (await opponent.send('playerCard')).key
  assert.notEqual(rotated, key)
  await checkLinks(rotated)
  await opponent.send('setPlayerPrivacy', { privacy: { ...privacy, audience: 'link' }, revision: 2 })
  await checkLinks()
  assert.equal(await host.send('visitPlayerCard', { key: rotated }), null)
  await opponent.send('setPlayerPrivacy', { privacy: privateProfile, revision: 3 })
  await checkLinks()
})
