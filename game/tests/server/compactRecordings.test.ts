import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync, inflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { english } from '../../engine/messages.ts'
import { compactRecordings } from '../../server/compactRecordings.ts'
import { matchStore } from '../../server/matchStore.ts'
import { gameSchema } from '../../server/schema.ts'
import { legacyWriter } from './legacyRecording.ts'
import { testDB } from './testServer.ts'

test('compaction preserves both seat replays and resumes from a direct checkpoint on the retained branch', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Resume a fork', { level: 1, seed: 'compact-recordings' })
  const saved = async () => (await db.query(`SELECT s.rev,s.parent,s.key,s.frame,d.label,d.memory,d.memory_rev
    FROM steps s LEFT JOIN decisions d USING (id,rev) WHERE s.id=$1 ORDER BY s.rev`, [game.id])).rows

  await drain()
  store.release(game.id)
  game.memory = { seen: { palisade: 1 } }
  await store.move(game, 'corp', 'hold')
  await store.move(game, 'corp', 'hold')
  game.memory.seen!.palisade = 2
  await store.move(game, 'corp', 'funding')
  await store.move(game, 'corp', 'hold')
  const abandoned = (await saved()).slice(3)
  await store.requestRewind(game, 'corp', 2)
  await store.move(game, 'corp', 'funding')
  game.memory.seen!.palisade = 2
  await store.move(game, 'corp', 'hold')
  await store.move(game, 'corp', 'concede')

  // Older writers retained discarded frames and wrote repeated full checkpoints.
  // Mixed-version data can already have readers pointing at a redundant full copy.
  for (const row of abandoned) {
    await db.query('UPDATE steps SET frame=$3,key=$4 WHERE id=$1 AND rev=$2', [game.id, row.rev, row.frame, row.key])
    await db.query('UPDATE decisions SET label=NULL,memory=$3,memory_rev=$4 WHERE id=$1 AND rev=$2',
      [game.id, row.rev, row.memory, row.memory_rev])
  }
  await db.query(`UPDATE decisions d SET memory=first.memory,memory_rev=NULL FROM decisions first
    WHERE first.id=d.id AND first.rev=1 AND d.id=$1 AND d.rev=2`, [game.id])
  await db.query('UPDATE decisions SET memory_rev=2 WHERE id=$1 AND rev=6', [game.id])
  const opening = (await saved())[0]
  const original = Buffer.concat([Buffer.from('\n'), inflateSync(opening.frame), Buffer.from('\n')])
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, deflateSync(original, { level: 1 })])

  const before = await saved()
  const replays = async () => {
    const reader = matchStore(db)
    const match = await reader.get('matches', game.id)
    return Promise.all([reader.replay(match, 'corp', 'corp'), reader.replay(match, 'runner', 'runner')])
  }
  const originalReplays = await replays()
  assert.equal(originalReplays[0].views.length, 6)
  assert.ok(originalReplays[1].views[0].corp.hand.every(card => !card.id))
  const preview = await compactRecordings(db, { apply: false })
  assert.deepEqual(await saved(), before)
  const result = await compactRecordings(db, { apply: true })
  assert.ok(preview.frameBytesSaved > 0 && result.frameBytesSaved > 0)
  const after = await saved()
  const metadata = (row: typeof opening) => {
    const message = row.key && JSON.parse(row.key).labelMessage
    return [row.rev, row.parent, message ? english(message) : row.label]
  }
  assert.deepEqual(after.map(metadata), before.map(metadata))
  for (const [i, row] of after.entries()) {
    if (row.rev === 3 || row.rev === 4) {
      assert.equal(row.frame.length, 0)
      assert.equal(row.key, null)
      assert.equal(row.label, row.rev === 3 ? 'Change credit sources' : 'Change next priority stop')
      assert.equal(row.memory, null)
      assert.equal(row.memory_rev, null)
    } else {
      if (row.rev === 0) assert.deepEqual(inflateSync(row.frame), original)
      else assert.deepEqual(row.frame, before[i].frame)
      assert.equal(row.key, before[i].key)
    }
  }
  assert.ok(after[0].frame.length < before[0].frame.length)
  assert.deepEqual(after.map(row => [row.rev, row.memory !== null, row.memory_rev]), [
    [0, false, null], [1, true, null], [2, false, 1], [3, false, null], [4, false, null],
    [6, false, 1], [7, true, null], [8, false, 7],
  ])
  assert.deepEqual(await replays(), originalReplays)
  const repeat = await compactRecordings(db, { apply: true })
  assert.equal(repeat.frameBytesSaved, 0)
  assert.deepEqual(await saved(), after)

  const fresh = matchStore(db)
  const resumed = await fresh.get('matches', game.id)
  await fresh.requestRewind(resumed, 'corp', 6)
  assert.deepEqual(resumed.memory, { seen: { palisade: 1 } })
  await fresh.move(resumed, 'corp', 'hold')
  assert.equal(resumed.winner, undefined)
  assert.ok(resumed.head > 8)
})

test('compaction rejects an off-branch memory reference or missing active payload without clearing the match', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  await db.query(`INSERT INTO matches VALUES ('fixture','corp','runner','{"head":3,"revision":3}')`)
  const frame = deflateSync('{"frame":{},"menu":[]}', { level: 1 })
  await db.query(`INSERT INTO steps SELECT 'fixture', rev, parent, NULL, NULL, $1::bytea
    FROM (VALUES (0,-1),(1,0),(2,0),(3,2)) nodes(rev,parent)`, [frame])
  await db.query(`INSERT INTO decisions(id,rev,memory,memory_rev) VALUES
    ('fixture',1,'{}',NULL),('fixture',2,'{}',NULL),('fixture',3,NULL,1)`)
  const state = async () => (await db.query(`SELECT rev,parent,frame,memory,memory_rev
    FROM steps LEFT JOIN decisions USING (id,rev) ORDER BY rev`)).rows
  const wrongBranch = await state()
  await assert.rejects(compactRecordings(db, { apply: true }), /checkpoint reference/i)
  assert.deepEqual(await state(), wrongBranch)
  await db.query("UPDATE decisions SET memory_rev=2 WHERE id='fixture' AND rev=3")
  await db.query("UPDATE steps SET frame=''::bytea WHERE id='fixture' AND rev=2")
  const missingPayload = await state()
  await assert.rejects(compactRecordings(db, { apply: true }), /active recording payload/i)
  assert.deepEqual(await state(), missingPayload)
})

test('a busy match keeps its data, and retry follows the head committed by the player', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  await db.query(`INSERT INTO matches VALUES ('playing','corp','runner','{"head":2,"revision":2}')`)
  const raw = '{"frame":{},"menu":[]}'
  const legacy = deflateSync(raw, { level: 1 })
  const canonical = deflateSync(raw, { level: 6 })
  assert.equal(canonical.length, legacy.length)
  assert.notDeepEqual(canonical, legacy)
  await db.query(`INSERT INTO steps SELECT 'playing', rev, parent, NULL, NULL,
    CASE WHEN rev=0 THEN $1::bytea ELSE $2::bytea END
    FROM (VALUES (0,-1),(1,0),(2,0)) nodes(rev,parent)`, [legacy, canonical])
  const player = new pg.Client({ connectionString: url })
  await player.connect()
  try {
    await player.query('BEGIN')
    await player.query(`UPDATE matches SET data='{"head":1,"revision":3}' WHERE id='playing'`)
    const skipped = await compactRecordings(db, { apply: true })
    assert.equal(skipped.busyMatches, 1)
    assert.equal(skipped.framesCleared, 0)
    assert.equal((await db.query('SELECT rev FROM steps WHERE octet_length(frame)=0')).rowCount, 0)
    await player.query('COMMIT')
  } finally {
    await player.end()
  }
  const retry = await compactRecordings(db, { apply: true })
  assert.equal(retry.busyMatches, 0)
  assert.equal(retry.framesCleared, 1)
  assert.equal(retry.framesRecompressed, 1)
  assert.deepEqual((await db.query('SELECT frame FROM steps WHERE rev=0')).rows[0].frame, canonical)
  assert.deepEqual((await db.query('SELECT rev FROM steps WHERE octet_length(frame)=0')).rows, [{ rev: 2 }])
  assert.equal((await compactRecordings(db, { apply: false })).framesRecompressed, 0)
})
