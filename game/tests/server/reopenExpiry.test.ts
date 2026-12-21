import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { reopenWindow, rewindBlock } from '../../protocol.ts'
import { adminReplay } from '../../server/adminPlayback.ts'
import { readArchiveBase, readStored } from '../../server/boardStorage.ts'
import { submitBugReport } from '../../server/bugReports.ts'
import { matchStore } from '../../server/matchStore.ts'
import { brief, playableHistory, type Match } from '../../server/model.ts'
import { replayLink, setReplayLink } from '../../server/replayLinks.ts'
import { compactFinished, sweepReplays } from '../../server/replayRetention.ts'
import { accountSchema, adminSchema, bugReportSchema, gameSchema } from '../../server/schema.ts'
import { recoverTotals } from '../../server/scorecards.ts'
import { localServer, optOutOfReplaySharing, session, testDB } from './testServer.ts'

test('a pending multiplayer rewind expires with the result window, before cleanup', async t => {
  const { peer, db } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  await optOutOfReplaySharing(db, corp, runner)
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { move, watch, stamp } = session(match)
  await move(corp, 'concede')
  const done = await watch(corp)
  await corp.send('rewind', { ...stamp(done), to: 0 })
  await runner.send('chat', { match, text: 'One moment' })
  const pending = await watch(runner)
  const end = done.brief.reopenExpiresAt!
  assert.equal(pending.brief.reopenExpiresAt, end)
  assert.equal(rewindBlock(pending.brief, end - 1), undefined)
  assert.match(rewindBlock(pending.brief, end)!, /30 minutes/)

  const store = matchStore(db)
  const m = await store.get('matches', match)
  assert.equal(end, m.lastActiveAt! + 30 * 60_000)
  m.lastActiveAt = Date.now() - reopenWindow
  await store.save(m)
  const target = stamp(pending)
  await assert.rejects(runner.send('answer', { ...target, proposal: pending.rewind!.proposal, agree: true }), /30 minutes/)
  await assert.rejects(corp.send('rewind', { ...target, to: 0 }), /30 minutes/)
  await assert.rejects(runner.send('history', target), /30 minutes/)
  for (const p of [corp, runner]) {
    const result = await watch(p)
    assert.equal(result.rewind, undefined)
    assert.equal(result.brief.winner, done.brief.winner)
    assert.equal(result.brief.replayExpiresAt, done.brief.replayExpiresAt)
  }
  const own = await corp.send('replay', { match, perspective: 'corp' })
  const link = await corp.send('setReplayLink', { ...target, perspective: 'corp', guests: false, key: null })
  await store.write(() => compactFinished(db, match))
  assert.deepEqual(await runner.send('linkedReplay', { match, key: link.key }), own)
  await assert.rejects(runner.send('replay', { match, perspective: 'corp' }), /shared/)
  for (const p of [corp, runner]) await p.send('rematch', target)
  assert.equal((await corp.send('inspect', { room })).match, undefined)
})

const seats = {
  corp: { owner: 'user', name: 'North', ready: true, deck: decks['starter-corp'] },
  runner: { owner: 'AI', name: 'Bot', ready: true, deck: decks['starter-runner'] },
}

test('only the latest finish closes recovery, preserving both seat recordings and a reported fork', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema + accountSchema + bugReportSchema + adminSchema)
  const store = matchStore(db)
  const m = await store.create(seats, 'Solo', { level: 1 })
  const match = m.id
  const compact = (now: number) => store.write(() => compactFinished(db, match, now))
  async function scheduled() {
    const jobs = new Map<string, number>()
    await store.write(() => sweepReplays(db, '', Date.now(), undefined, [], (id, at) => jobs.set(id, at)))
    return jobs.get(match)
  }
  async function play(side: 'corp' | 'runner', kind: string) {
    const action = (await store.head(m)).frame[side].actions.find(a => a.kind === kind)!
    await store.move(m, side, action.key)
  }
  m.memory = { seen: { palisade: 1 } }
  await play('corp', 'keep')
  await play('runner', 'keep')
  const fork = m.head
  await play('corp', 'draw')
  const draw = m.head
  await store.move(m, 'corp', 'concede')
  const report = await store.write(() => submitBugReport(db, seats.corp.owner, {
    page: 'table', description: 'Unexpected board', width: 390, height: 844,
    position: { match, branch: m.branch, step: draw, perspective: 'corp' },
  }))
  m.lastActiveAt! -= 60_000
  const first = brief(m, 'corp').reopenExpiresAt!
  await store.requestRewind(m, 'corp', fork)
  assert.equal(brief(m, 'corp').reopenExpiresAt, undefined)
  assert.equal(await compact(first), false)
  assert.equal(m.memory.seen?.palisade, 1)
  await play('corp', 'credit')
  await store.move(m, 'runner', 'concede')
  const end = brief(m, 'corp').reopenExpiresAt!
  assert.ok(end > first)
  assert.equal(await scheduled(), end)
  assert.equal(await compact(end - 1), false)
  assert.ok((await readArchiveBase(db, match, draw)).state.engine)
  delete m.scorecards
  await store.save(m)
  const record = async (result: Match) => ({
    corp: await store.playback(result, 'corp', 'corp'),
    runner: await store.playback(result, 'runner', 'runner'),
    log: await store.matchLog(result, 'corp', result.head),
    report: await adminReplay(db, { match, report }, true),
    totals: (await store.read(() => recoverTotals(db, match)))!.scorecards,
  })
  const before = await record(m)
  assert.equal(before.totals.runner.corp.basicCredit, 1)
  assert.equal(await compact(end), true)
  assert.equal(await scheduled(), undefined)
  assert.equal(await compact(end), false)
  const saved = await store.get('matches', match)
  assert.equal(saved.recordingEpoch, (m.recordingEpoch ?? 0) + 1)
  assert.equal(playableHistory(saved), undefined)
  assert.deepEqual(saved.memory, {})
  assert.equal((await db.query('SELECT rev FROM decisions WHERE id=$1', [match])).rowCount, 0)
  for (const rev of [0, fork, draw]) assert.equal((await readArchiveBase(db, match, rev)).state.engine, undefined)
  assert.deepEqual(await record(saved), before)
  await store.write(() => sweepReplays(db, '', m.replayExpiresAt!))
  assert.equal((await db.query('SELECT rev FROM steps WHERE id=$1', [match])).rowCount, 0)
})

test('a replay link revoked during compaction stays revoked', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create(seats, 'Solo', { level: 1 })
  await store.move(m, 'corp', 'concede')
  const { branch } = m
  const link = setReplayLink(m, 'corp', { branch, key: null, perspective: 'corp', guests: true })!
  m.lastActiveAt = Date.now() - reopenWindow
  await store.save(m)
  const peer = new pg.Client({ connectionString: url })
  await peer.connect()
  try {
    await peer.query("SET lock_timeout = '1s'")
    const other = matchStore(peer)
    const query = db.query.bind(db)
    const duringRead = t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
      const result = await query(sql, values)
      if (result.fields.some(f => f.name === 'frame')) {
        duringRead.mock.restore()
        await other.write(async () => {
          const locked = await other.get('matches', m.id)
          setReplayLink(locked, 'corp', { branch, key: link.key, revoke: true })
          await other.save(locked)
        })
      }
      return result
    })
    assert.equal(await store.write(() => compactFinished(db, m.id)), false)
    assert.ok((await readArchiveBase(db, m.id, 0)).state.engine)
    assert.equal(await store.write(() => compactFinished(db, m.id)), true)
    assert.equal(replayLink(await store.get('matches', m.id), 'corp', branch), null)
  } finally {
    await peer.end()
  }
})

test('an undated finish cannot reopen and a bad checksum leaves the whole recording untouched', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create(seats, 'Solo', { level: 1 })
  // Damage in the second batch must preserve even the first batch.
  for (let i = 0; i < 64; i++) await store.move(m, 'corp', 'hold')
  await store.move(m, 'corp', 'concede')
  delete m.lastActiveAt
  await store.save(m)
  await assert.rejects(store.requestRewind(m, 'corp', 0), /30 minutes/)
  const { rows: [{ frame }] } = await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=$2', [m.id, m.head])
  const changed = { ...readStored(frame), build: 'wrong' }
  const replace = (bytes: Buffer) => db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [m.id, m.head, bytes])
  await replace(Buffer.concat([frame.subarray(0, 3), deflateSync(JSON.stringify(changed))]))
  await assert.rejects(store.write(() => compactFinished(db, m.id)), /incomplete/)
  assert.ok((await readArchiveBase(db, m.id, 0)).state.engine)
  assert.equal((await store.get('matches', m.id)).playbackOnly, undefined)
  await replace(frame)
  assert.equal(await store.write(() => compactFinished(db, m.id)), true)
})
