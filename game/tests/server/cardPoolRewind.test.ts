import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { encodePosition, expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

test('Rewind before the first move on a new build pins the original pool across restarts', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Old pool', { level: 1 })
  for (const kind of ['keep', 'keep', 'credit']) {
    const { frame } = await store.head(m)
    const side = frame.corp.decision
    await store.move(m, side, frame[side].actions.find(o => o.kind === kind)!.key)
  }
  // Re-encode this private fixture without the position and match pins.
  let original: ArchiveBase | undefined, prior: ArchiveBase | undefined
  const steps = (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  for (const { rev, frame } of steps) {
    const saved = readStored(frame)
    original = expandArchive(saved, rev, original)
    const state = structuredClone(original.state)
    delete state.engine!.root.cardPoolVersion
    delete state.engine!.root.wire
    const { hash, delta, ...header } = saved
    header.build = 'older-writer'
    const bytes = encodePosition(header, rev, state, prior)
    prior = expandArchive(readStored(bytes), rev, prior)
    await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [m.id, rev, bytes])
  }
  delete m.cardPoolVersion
  m.version = 'older-writer'
  await store.save(m)

  const cold = matchStore(db)
  await cold.requestRewind(await cold.get('matches', m.id), 'corp', steps.at(-1)!.parent)
  const next = matchStore(db)
  const restored = await next.get('matches', m.id)
  assert.equal(restored.cardPoolVersion, 1)
  const { frame } = await next.head(restored)
  await next.move(restored, 'corp', frame.corp.actions.find(o => o.kind === 'credit')!.key)
  assert.equal((await next.get('matches', m.id)).cardPoolVersion, 1)
})
