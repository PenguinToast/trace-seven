import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { releaseNumber, version } from '../../version.ts'
import { migrateRecovery } from '../../server/migrateRecovery.ts'
import type { Match } from '../../server/model.ts'
import { deal, decode, encode, moveFrom, type Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

test('migration verifies both rewind branches before changing the match and keeps the original history and save metadata', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const m: Match = { id: 'game', title: 'Table', at: 29, head: 3, revision: 5, branch: 1,
    room: 'room', seed: 'migrate-db', version: 'last-address/2-fixture', shares: [], votes: [], memory: {},
    seats: { corp: { owner: 'p', name: 'Player', deck: decks['starter-corp'], ready: true },
      runner: { owner: 'r', name: 'Runner', deck: decks['starter-runner'], ready: true } } }
  await db.query('INSERT INTO matches VALUES ($1,$2,$3,$4)', [m.id, 'p', 'r', JSON.stringify(m)])
  const original = deal(m)
  const opening = encode(original.frame(), original.menu())
  await db.query('INSERT INTO steps VALUES ($1,0,-1,NULL,NULL,$2)', [m.id, opening])
  for (const [rev, side] of [[1, 'runner'], [3, 'corp']] as const) {
    const game = deal(m)
    const input = game.record(side, 'concede')
    await db.query('INSERT INTO steps VALUES ($1,$2,0,$3,$4,$5)',
      [m.id, rev, side, JSON.stringify({ key: 'concede', input }), encode(game.frame(), game.menu())])
  }
  const read = async () => (await db.query<Step>('SELECT * FROM steps ORDER BY rev')).rows
  const before = await read()
  await db.query('UPDATE steps SET frame=$1 WHERE rev=3', [opening])
  await assert.rejects(migrateRecovery(db, true), /board differs/)
  assert.deepEqual((await read()).slice(0, 2), before.slice(0, 2))
  await db.query('UPDATE steps SET frame=$1 WHERE rev=3', [before[2].frame])
  const preview = await migrateRecovery(db, false)
  assert.deepEqual(preview, { matches: 1, retainedPositions: 3, matchesToUpgrade: 1, positionsToUpgrade: 3 })
  assert.deepEqual(await read(), before)
  assert.deepEqual(await migrateRecovery(db, true), preview)
  const after = await read()
  for (const [i, step] of after.entries()) {
    assert.deepEqual(decode(step).frame, decode(before[i]).frame)
    assert.match(decode(step).digest!, /^2:/)
    if (step.rev) assert.equal(moveFrom(step.key).parentDigest, decode(after[0]).digest)
  }
  const saved = JSON.parse((await db.query('SELECT data FROM matches')).rows[0].data)
  assert.deepEqual(saved, { ...m, version, rulesRelease: releaseNumber })
  assert.equal((await migrateRecovery(db, true)).matchesToUpgrade, 0)
  assert.equal((await migrateRecovery(db, false, true)).matchesToUpgrade, 0)
  const bad = decode(after[1])
  await db.query('UPDATE steps SET frame=$1 WHERE rev=1', [encode(bad.frame, bad.menu!, '2:' + '0'.repeat(64), bad.build)])
  await assert.rejects(migrateRecovery(db, false, true), /digest differs/)
})
