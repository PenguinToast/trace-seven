import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync, inflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { english } from '../../engine/messages.ts'
import { compactReplayVersion } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { promoteReplays } from '../../server/promoteReplays.ts'
import { decode, type Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

const displayFields = new Set(['promptMessage', 'pickHintMessage', 'labelMessage', 'logMessages'])
const legacy = (recording: unknown) =>
  JSON.stringify(recording, (k, value) => displayFields.has(k) ? undefined : value)

test('promotion keeps recovery inputs, pinned branches and each seat’s own log across a rewind', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Old game', { level: 1, seed: 'migrate-replay' })
  await store.move(game, 'corp', 'hold')
  await db.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=1', [game.id])
  await store.move(game, 'corp', 'hold')
  await store.requestRewind(game, 'corp', 0)
  await store.move(game, 'corp', 'funding')
  game.version = 'earlier-engine'
  await store.save(game)

  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  const history = async () => (await db.query('SELECT * FROM decisions WHERE id=$1 ORDER BY rev', [game.id])).rows
  for (const step of await steps()) {
    if (!step.frame.length) continue
    // Start with text-only saves and an opening frame from the transitional
    // writer, which already supplied messages alongside every caption.
    const record = JSON.parse(inflateSync(step.frame).toString())
    assert.equal(record.formatVersion, compactReplayVersion)
    assert(!('log' in record.frame.corp))
    assert(!('label' in record.frame.corp.actions[0]))
    record.frame = decode(step).frame
    delete record.formatVersion
    record.build = game.version
    if (step.rev) record.frame.corp.log.push('Unpublished Corp choice from retired rules')
    record.futureField = { preserved: true }
    if (step.rev) {
      const label = english(JSON.parse(step.key).labelMessage)
      await db.query('UPDATE decisions SET label=$3 WHERE id=$1 AND rev=$2', [game.id, step.rev, label])
    }
    const key = step.rev === 0 ? step.key : step.rev === 1 ? 'retired-input' : legacy(JSON.parse(step.key))
    await db.query('UPDATE steps SET frame=$3,key=$4 WHERE id=$1 AND rev=$2',
      [game.id, step.rev, deflateSync(step.rev ? legacy(record) : JSON.stringify(record), { level: 1 }), key])
  }
  const before = await steps(), decisions = await history()
  assert.deepEqual(before.map(s => !!s.frame.length), [true, true, false, true])
  const old = decode(before[3]).frame
  const keep = old.corp.actions.find(a => a.kind === 'keep')!
  assert.equal(english(keep.labelMessage!), keep.label)
  assert.equal(old.corp.logMessages!.at(-1)!.raw, old.corp.log.at(-1))
  assert.ok(!JSON.stringify(old.runner).includes('Unpublished Corp choice'))

  const preview = await promoteReplays(db, { apply: false })
  assert.equal(preview.needsPromotion, 3)
  assert.equal(preview.decisionMessages, 1)
  assert.equal(preview.redundantLabels, 1)
  assert.equal(preview.retiredMoves, 1)
  assert.ok(preview.unknownMessages >= 2)
  assert.deepEqual(await steps(), before)
  assert.deepEqual(await history(), decisions)
  const writer = new pg.Client({ connectionString: url })
  await writer.connect()
  try {
    await writer.query('BEGIN')
    await writer.query('SELECT id FROM matches WHERE id=$1 FOR UPDATE', [game.id])
    assert.equal((await promoteReplays(db, { apply: true })).busy, 3)
    assert.deepEqual(await steps(), before)
    assert.deepEqual(await history(), decisions)
    await writer.query('COMMIT')
  } finally {
    await writer.end()
  }

  const applied = await promoteReplays(db, { apply: true })
  assert.equal(applied.updated, 3)
  assert.equal(applied.plannedByteChange, preview.plannedByteChange)
  const after = await steps()
  const bytes = (rows: Step[]) => rows.reduce((n, row) => n + row.frame.length + Buffer.byteLength(row.key ?? ''), 0)
  assert.equal(bytes(after) - bytes(before) - Buffer.byteLength(decisions.at(-1).label), preview.plannedByteChange)
  assert.deepEqual(await history(), decisions.map(d => d.rev === after[3].rev ? { ...d, label: null } : d))
  assert.deepEqual(after.map(({ frame, key, ...row }) => row), before.map(({ frame, key, ...row }) => row))
  assert.deepEqual(after[2], before[2])
  assert.equal(after[0].key, before[0].key)
  assert.equal(after[1].key, 'retired-input')
  const move = JSON.parse(after[3].key)
  assert.equal(english(move.labelMessage), decisions.at(-1).label)
  assert.equal(legacy(move), before[3].key)
  for (const i of [0, 1, 3]) {
    const record = JSON.parse(inflateSync(after[i].frame).toString())
    assert.equal(record.formatVersion, compactReplayVersion)
    assert(!('log' in record.frame.corp))
    assert(!('prompt' in record.frame.corp))
    assert(!('label' in record.frame.corp.actions[0]))
    assert(record.frame.corp.logMessages.every((entry: object) => !('raw' in entry)))
    const prior = JSON.parse(inflateSync(before[i].frame).toString())
    assert.deepEqual({ ...record, formatVersion: undefined, frame: decode(after[i]).frame },
      { ...prior, formatVersion: undefined, frame: decode(before[i]).frame })
  }
  assert.equal((await promoteReplays(db, { apply: true })).needsPromotion, 0)
  assert.deepEqual(await steps(), after)
  const fresh = matchStore(db)
  const restored = await fresh.get('matches', game.id)
  await fresh.move(restored, 'corp', keep.key)
  assert.equal((await fresh.head(restored)).frame.corp.decision, 'runner')
})

test('promotion skips corrupt frames and conflicting metadata while processing later pages and label-only upgrades', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Archived moves', { level: 1, seed: 'old-moves' })
  await store.move(game, 'corp', 'hold')
  const original = (await db.query('SELECT key,frame FROM steps WHERE id=$1 AND rev=1', [game.id])).rows[0]
  const label = english(JSON.parse(original.key).labelMessage)
  const key = '  ' + legacy(JSON.parse(original.key)) + '\n'
  await db.query(`INSERT INTO steps(id,rev,parent,side,key,frame)
    SELECT $1, n, 0, 'corp', $2, $3 FROM generate_series(2,66) n`, [game.id, key, original.frame])
  await db.query(`INSERT INTO decisions(id,rev,label)
    SELECT id, n, $2 FROM decisions CROSS JOIN generate_series(2,66) n WHERE id=$1 AND rev=1`, [game.id, label])
  // A previously promoted move needs only the redundant SQL label removed.
  await db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=3', [game.id, original.key])
  await db.query("UPDATE steps SET frame='bad'::bytea WHERE id=$1 AND rev=2", [game.id])
  await db.query("UPDATE decisions SET label='Different decision' WHERE id=$1 AND rev=1", [game.id])
  const result = await promoteReplays(db, { apply: true })
  assert.equal(result.scanned, 67)
  assert.equal(result.invalid, 2)
  assert.equal(result.updated, 64)
  assert.equal(result.decisionMessages, 63)
  assert.equal(result.redundantLabels, 64)
  const labels = await db.query('SELECT rev,label FROM decisions WHERE id=$1 AND label IS NOT NULL ORDER BY rev', [game.id])
  assert.deepEqual(labels.rows, [{ rev: 1, label: 'Different decision' }, { rev: 2, label }])
  const { rows } = await db.query('SELECT rev,key,frame FROM steps WHERE id=$1 AND rev IN (1,2,66) ORDER BY rev', [game.id])
  assert.equal(rows[0].key, original.key)
  assert.equal(rows[1].key, key)
  assert.equal(rows[1].frame.toString(), 'bad')
  assert.deepEqual(rows[2].frame, original.frame)
  assert.ok(rows[2].key.startsWith(key.trimEnd().slice(0, -1) + ',"labelMessage":'))
  assert.equal((await promoteReplays(db, { apply: false })).needsPromotion, 0)
})
