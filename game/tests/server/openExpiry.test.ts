import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { decks } from '../../catalog.ts'
import { heistEdition } from '../../heist/model.ts'
import { matchErrors } from '../../protocol.ts'
import { limits } from '../../server/limits.ts'
import { matchStore } from '../../server/matchStore.ts'
import { guestLifetime, replayLifetime, sweepReplays } from '../../server/replayRetention.ts'
import { startSolo } from '../../server/solo.ts'
import { localServer, session, type Peer } from './testServer.ts'

const day = 86400000
const skirmish = { side: 'corp', level: 0, deck: decks['starter-corp'], enemy: decks['starter-runner'] }

async function fixture(t: TestContext) {
  const { db } = await localServer(t)
  return { db, store: matchStore(db) }
}

test('multiplayer moves and accepted rewinds renew the deadline, while finishing starts replay retention', async t => {
  const { store } = await fixture(t)
  let now = Date.now()
  t.mock.method(Date, 'now', () => now)
  const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })
  const m = await store.create({ corp: seat('corp'), runner: seat('runner') }, 'Table', { room: 'table', seed: 'expiry' })
  assert.equal(m.openExpiresAt, now + 30 * day)
  now += day
  const keep = (await store.head(m)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(m, 'corp', keep.key)
  const deadline = now + 30 * day
  assert.equal(m.openExpiresAt, deadline)
  now += day
  await store.move(m, 'runner', 'windows')
  assert.equal(m.openExpiresAt, deadline)
  await store.requestRewind(m, 'runner', 0)
  assert.equal(m.openExpiresAt, deadline)
  now += day
  await store.write(() => store.answerRewind(m, 'corp', m.rewind!.proposal, true))
  assert.equal(m.openExpiresAt, now + 30 * day)
  await store.move(m, 'corp', 'concede')
  now += 31 * day
  const result = await store.get('matches', m.id)
  assert.equal(result.openExpiresAt, undefined)
  assert.equal(result.replayExpiresAt, now - 31 * day + replayLifetime)
  assert.equal(result.winner, 'runner')
})

test('legacy games get one full window and cached lists and attempts expire before the next sweep', async t => {
  const { db, store } = await fixture(t)
  const initial = Date.now()
  let now = initial
  t.mock.method(Date, 'now', () => now)
  const player = { owner: 'alice', name: 'Alice', ready: true, account: true }
  const guest = { ...player, owner: 'guest', account: false }
  const start = async (input: Record<string, unknown>, seat = player) => {
    const { value } = await store.write(() => startSolo(store, limits(db), { ...seat }, input))
    return store.get('matches', value)
  }
  const lesson = await start({ side: 'corp', level: 0, runId: 'lessons', lesson: 'corpIntro' })
  const practice = await start({ side: 'corp', level: 0, runId: 'practice', chapter: 4 })
  const puzzle = { puzzle: 'pocket-change' }
  const attempt = await start(puzzle, guest)
  const game = await start(skirmish)
  const heist = await start({ heist: { edition: heistEdition, runner: 'criminal', signature: 'docklands_pass',
    security: 1, rule: 'subsidy', job: 'warehouse', attempt: 1 } })
  for (const m of [lesson, practice, attempt]) assert.equal(m.openExpiresAt, initial + 7 * day)
  assert.equal(attempt.guestExpiresAt, initial + guestLifetime)
  assert.equal(game.openExpiresAt, initial + 30 * day)
  assert.equal(heist.openExpiresAt, initial + 30 * day)

  for (const m of [lesson, game, heist]) {
    delete m.openExpiresAt
    m.at = initial - 100 * day
    await store.save(m)
  }
  await store.write(() => sweepReplays(db))
  now += day
  await store.write(() => sweepReplays(db))
  assert.equal((await store.get('matches', lesson.id)).openExpiresAt, initial + 7 * day)
  assert.equal((await store.get('matches', game.id)).openExpiresAt, initial + 30 * day)
  assert.equal((await store.get('matches', heist.id)).openExpiresAt, initial + 30 * day)

  const active = async () => (await store.archive.page(player.owner, '', 1, 0, false)).games
  const lobby = () => store.archive.lobbyGames(player.owner)
  const chapter = () => store.archive.chapterAttempt(player.owner, 'practice', 4)
  now = initial + 7 * day - 1
  assert.equal((await active()).length, 4)
  assert.equal((await lobby()).length, 4)
  assert.equal((await chapter())?.id, practice.id)
  assert.equal((await start(puzzle, guest)).id, attempt.id)
  now++
  for (const games of [await active(), await lobby()])
    assert.deepEqual(new Set(games.map(g => g.id)), new Set([game.id, heist.id]))
  assert.equal(await chapter(), undefined)
  for (const m of [lesson, practice, attempt])
    await assert.rejects(store.get('matches', m.id), { message: 'Table unavailable' })
  assert.notEqual((await start(puzzle, guest)).id, attempt.id)
  now = initial + 30 * day
  assert.deepEqual(await active(), [])
  assert.ok((await lobby()).find(g => g.id === heist.id)?.heistAbandoned)
})

test('the 16-game cap identifies the full player and one expired table frees both seats before cleanup', async t => {
  const { db, peer } = await localServer(t, { PUBLIC_ORIGIN: 'https://table.example.org', AI_DELAY: '60000' })
  const corp = await peer('Alice'), runner = await peer('Rook')
  const table = async () => {
    const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
    await runner.send('join', { room, side: 'runner' })
    await corp.send('ready', { room, ready: true })
    return room
  }
  const first = await table()
  await runner.send('ready', { room: first, ready: true })
  const { match } = await corp.send('inspect', { room: first })
  const game = session(match)
  const snap = await game.watch(corp)
  const fill = async (player: Peer) => {
    // The shared table and fifteen skirmishes fill this player's allocation.
    const id = await player.send('solo', skirmish)
    await db.query(`INSERT INTO matches(id,c,r,data)
      SELECT id || '-' || n,c,r,jsonb_set(data::jsonb,'{id}',to_jsonb(id || '-' || n))::text
      FROM matches CROSS JOIN generate_series(1,14) n WHERE id=$1`, [id])
  }
  await fill(corp)
  assert.equal((await corp.send('openMatches')).length, 16)
  assert.deepEqual((await runner.send('openMatches')).map((g: { id: string }) => g.id), [match])
  const room = await table()
  const ready = () => runner.send('ready', { room, ready: true })
  await assert.rejects(ready(), { message: matchErrors.opponentFull })
  await fill(runner)
  await assert.rejects(ready(), { message: matchErrors.full })
  const store = matchStore(db)
  const old = await store.get('matches', match)
  old.openExpiresAt = Date.now()
  await store.save(old)
  assert.ok(!(await store.listRooms()).some(r => r.id === first))
  await assert.rejects(corp.send('move', { ...game.stamp(snap), key: 'concede' }), { message: matchErrors.expired })
  await assert.rejects(game.watch(runner), { message: matchErrors.expired })
  await assert.rejects(game.watch(await peer('Other')), { message: 'Table unavailable' })
  assert.equal((await corp.send('openMatches')).length, 15)
  await assert.rejects(game.history(corp), { message: matchErrors.expired })
  await ready()
  assert.ok((await runner.send('inspect', { room })).match)
  assert.equal((await db.query('SELECT id FROM matches WHERE id=$1', [match])).rowCount, 1)
  const removed: string[] = []
  await store.write(() => sweepReplays(db, '', Date.now(), undefined, removed))
  assert.deepEqual(removed, [first])
  for (const table of ['matches', 'steps', 'decisions'])
    assert.equal((await db.query('SELECT id FROM ' + table + ' WHERE id=$1', [match])).rowCount, 0)
  assert.ok((await runner.send('inspect', { room })).match)
})

test('either waiting seat can concede, but never from an outdated selection', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('Dealer'), runner = await peer('Rook')
  for (const waiting of [runner, corp]) {
    const room = await corp.send('room', { format: 'starter', side: 'corp' })
    await runner.send('join', { room, side: 'runner' })
    for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
    const { match } = await corp.send('inspect', { room })
    const game = session(match)
    const initial = await game.watch(waiting)
    if (waiting === corp) {
      await game.move(corp, 'keep')
      await assert.rejects(corp.send('move', { ...game.stamp(initial), key: 'concede' }), /board changed/)
      await runner.send('rewind', { ...game.stamp(await game.watch(runner)), to: 0 })
    }
    const snap = await game.watch(waiting)
    const winner = waiting === corp ? 'runner' : 'corp'
    assert.equal(snap.view.decision, winner)
    assert.equal(!!snap.rewind, waiting === corp)
    await waiting.send('move', { ...game.stamp(snap), key: 'concede' })
    for (const p of [corp, runner]) {
      const done = await game.watch(p)
      assert.equal(done.brief.winner, winner)
      assert.equal(done.brief.winCondition, 'concession')
      assert.equal(done.rewind, undefined)
      assert.deepEqual(await p.send('openMatches'), [])
    }
  }
})
