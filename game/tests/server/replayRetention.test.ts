import assert from 'node:assert/strict'
import test from 'node:test'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import { replayLifetime, sweepReplays } from '../../server/replayRetention.ts'
import { gameSchema } from '../../server/schema.ts'
import { recoverTotals, saveTotals } from '../../server/scorecards.ts'
import { localServer, optOutOfReplaySharing, session, testDB } from './testServer.ts'

test('a finished game expires on both seats before cleanup and retains its result afterwards', async t => {
  const { peer, db, restart } = await localServer(t)
  const corp = await peer('a'), runner = await peer('Rook'), guest = await peer('c')
  await optOutOfReplaySharing(db, corp, runner)
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: false, spectators: true })
  await runner.send('join', { room, side: 'runner', name: 'Rook' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true, spectators: true })
  const { match } = await corp.send('inspect', { room })
  const { move, watch, stamp } = session(match)
  const before = Date.now()
  await move(corp, 'concede')
  const done = await watch(corp)
  const end = done.brief.replayExpiresAt!
  assert.ok(before + 90 * 86400000 <= end && end <= Date.now() + 90 * 86400000)
  await runner.send('chat', { match, text: 'Good game' })
  await corp.send('log', stamp(done))
  await corp.send('rewind', { ...stamp(done), to: 0 })
  const pending = await watch(runner)
  assert.equal(pending.brief.replayExpiresAt, end)
  const store = matchStore(db)
  const m = await store.get('matches', match)
  m.replayExpiresAt = Date.now()
  await store.save(m)

  for (const op of ['replay', 'log', 'watch', 'history', 'share', 'rewind'])
    await assert.rejects(corp.send(op, { ...stamp(pending), perspective: 'corp' }), /recording expired/)
  await assert.rejects(runner.send('answer', { ...stamp(pending), proposal: pending.rewind!.proposal, agree: true }), /expired/)
  await assert.rejects(guest.send('spectate', { match, perspective: 'public' }), /Table unavailable/)
  assert.equal((await db.query('SELECT rev FROM steps WHERE id=$1', [match])).rowCount, 2)

  await restart()
  const back = await peer('a')
  await assert.rejects(watch(back), /expired/)
  const result = back.lobby().games[0]
  assert.equal(result.replayExpired, true)
  assert.equal(result.opponent.name, 'Rook')
  assert.equal(result.totals?.corp.basicCredit, 0)
  for (const key of ['id', 'title', 'at', 'winner', 'reason', 'score', 'identities', 'totals'] as const)
    assert.deepEqual(result[key], done.brief[key])
  const saved = await store.get('matches', match)
  assert.ok(!saved.seed && !saved.messages && !saved.rewind && !saved.seats.runner.deck)
  assert.equal(saved.lastActiveAt, end - replayLifetime)
  assert.equal(saved.publicSeats, true)
  for (const table of ['steps', 'decisions'])
    assert.equal((await db.query('SELECT rev FROM ' + table + ' WHERE id=$1', [match])).rowCount, 0)
  assert.equal((await db.query('SELECT id FROM rooms WHERE id=$1', [room])).rowCount, 0)
})

test('two warm pods carry the same totals across handoffs as a verified branch scan', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const first = matchStore(db), second = matchStore(db)
  const { id } = await first.create({
    corp: { owner: 'corp', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'runner', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Ranked', { room: 'room' })
  await second.head(await second.get('matches', id))
  for (const [store, side, kind] of [
    [first, 'corp', 'keep'], [second, 'runner', 'keep'], [first, 'corp', 'draw'], [second, 'corp', 'credit'],
  ] as const) {
    const m = await store.get('matches', id)
    const action = (await store.head(m)).frame[side].actions.find(a => a.kind === kind)!
    await store.move(m, side, action.key)
  }
  const m = await first.get('matches', id)
  await first.move(m, 'corp', 'concede')
  const saved = m.scorecards!
  assert.equal(saved.runner.corp.draws, 2)
  assert.equal(saved.corp.corp.basicCredit, 1)
  delete m.scorecards
  await first.save(m)
  assert.deepEqual((await first.read(() => recoverTotals(db, id)))?.scorecards, saved)
})

test('successive warm rewinds keep both scorecards on the surviving line', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'corp', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'runner', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Ranked', { room: 'room' })
  async function play(side: 'corp' | 'runner', kind: string) {
    const action = (await store.head(m)).frame[side].actions.find(a => a.kind === kind)!
    await store.write(() => store.move(m, side, action.key))
  }
  async function rewind(to: number) {
    await store.write(() => store.requestRewind(m, 'corp', to))
    if (m.rewind) await store.write(() => store.answerRewind(m, 'runner', m.rewind!.proposal, true))
  }
  await play('corp', 'keep')
  await play('runner', 'keep')
  const start = m.head
  await play('corp', 'draw')
  const afterDraw = m.head
  await play('corp', 'credit')
  await rewind(afterDraw)
  await play('corp', 'draw')
  await rewind(start)
  await play('corp', 'credit')
  await store.write(() => store.move(m, 'corp', 'concede'))
  const saved = (await store.get('matches', m.id)).scorecards!
  assert.equal(saved.branch, 2)
  assert.equal(saved.corp.corp.basicDraw, 0)
  assert.equal(saved.runner.corp.basicCredit, 1)
  delete m.scorecards
  await store.save(m)
  assert.deepEqual((await store.read(() => recoverTotals(db, m.id)))?.scorecards, saved)
})

test('a cold branch backfills both seats without overwriting a reopened result', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const m = await matchStore(db).create({
    corp: { owner: 'corp', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'runner', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Ranked', { room: 'room' })
  let store = matchStore(db)
  async function play(side: 'corp' | 'runner', kind: string) {
    const action = (await store.head(m)).frame[side].actions.find(a => a.kind === kind)!
    await store.move(m, side, action.key)
  }
  await play('corp', 'keep')
  await play('runner', 'keep')
  const to = m.head
  store = matchStore(db) // A new pod has no counts for the first two decisions.
  await play('corp', 'draw')
  await store.move(m, 'corp', 'concede')
  assert.equal(m.scorecards, undefined)
  const missing: string[] = []
  await store.write(() => sweepReplays(db, '', Date.now(), id => missing.push(id)))
  assert.deepEqual(missing, [m.id])
  const first = await store.read(() => recoverTotals(db, m.id))
  assert.equal(first?.scorecards.runner.corp.basicDraw, 1)
  await store.requestRewind(m, 'corp', to)
  await store.answerRewind(m, 'runner', m.rewind!.proposal, true)
  await play('corp', 'credit')
  await store.move(m, 'corp', 'concede')
  await store.write(() => saveTotals(db, first!))
  assert.equal((await store.get('matches', m.id)).scorecards, undefined)
  const second = await store.read(() => recoverTotals(db, m.id))
  await store.write(() => saveTotals(db, second!))
  assert.equal(await store.read(() => recoverTotals(db, m.id)), undefined)
  await store.write(() => sweepReplays(db, '', m.replayExpiresAt!))
  for (const owner of ['corp', 'runner']) {
    const [game] = (await store.archive.page(owner, '', 2, 0, false)).games
    assert.ok(game.replayExpired)
    assert.equal(game.totals?.corp.basicDraw, 0)
    assert.equal(game.totals?.corp.basicCredit, 1)
    assert.equal(game.totals?.corp.draws, 1)
  }
})

test('a rewind cancels cleanup; the next finish expires all branches while preserving a reused room', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const seats = {
    corp: { owner: 'corp', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'runner', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }
  const m = await store.create(seats, 'Ranked', { room: 'room' })
  m.at -= 2 * replayLifetime
  await store.move(m, 'corp', 'concede')
  // Legacy games had no finish timestamp or score. A second sweep must
  // preserve the first deadline and both seats.
  delete m.replayExpiresAt
  await store.save(m)
  // Run the old recording's deadline while the newly reopened board
  // is still active, one day into its 30-day window.
  const start = Date.now() - replayLifetime + 86400000
  const sweep = (now: number) => store.write(() => sweepReplays(db, '', now))
  await sweep(start)
  await sweep(Date.now())
  const finished = await store.get('matches', m.id)
  const deadline = start + replayLifetime
  assert.equal(finished.replayExpiresAt, deadline)
  assert.deepEqual(finished.seats, m.seats)
  await store.requestRewind(finished, 'corp', 0)
  const peer = new pg.Client({ connectionString: url })
  await peer.connect()
  try {
    const other = matchStore(peer)
    await other.write(async () => {
      const locked = await other.get('matches', m.id)
      await other.answerRewind(locked, 'runner', locked.rewind!.proposal, true)
      await sweep(deadline)
    })
  } finally {
    await peer.end()
  }
  await sweep(deadline)
  const reopened = await store.get('matches', m.id)
  assert.equal(reopened.replayExpiresAt, undefined)
  await store.move(reopened, 'runner', 'concede')
  assert.ok(reopened.replayExpiresAt! > deadline)
  await store.saveRoom({ id: 'room', seats, title: 'Next match', format: 'starter', private: true })
  const score = reopened.score
  delete reopened.score
  await store.save(reopened)
  await sweep(reopened.replayExpiresAt! - 1)
  assert.equal((await db.query('SELECT rev FROM steps')).rowCount, 3)
  await sweep(reopened.replayExpiresAt!)
  const [summary] = await store.archive.lobbyGames('runner')
  assert.equal(summary.winner, 'corp')
  assert.deepEqual(summary.score, score)
  assert.equal(summary.replayExpired, true)
  assert.equal((await db.query('SELECT rev FROM steps')).rowCount, 0)
  assert.equal((await db.query('SELECT rev FROM decisions')).rowCount, 0)
  assert.equal((await store.get('rooms', 'room')).title, 'Next match')
})
