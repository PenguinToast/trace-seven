import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { earlyMarketingPool } from '../../engine/cardPool.ts'
import { encodePosition, expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

for (const clue of ['opening build', 'pending selection'] as const) {
  test('Rewind before the first new move retains a legacy pool identified by ' + clue, async t => {
    const { db } = await testDB(t)
    await db.query(gameSchema)
    const store = matchStore(db)
    const m = await store.create({
      corp: { owner: 'c', name: 'Corp', ready: true, deck: {
        ...decks['starter-corp'], cards: { targeted_marketing: 20 },
      } },
      runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
    }, 'Old pool', { level: 1 })
    for (const kind of ['keep', 'keep', 'play']) {
      const { frame } = await store.head(m)
      const side = frame.corp.decision
      await store.move(m, side, frame[side].actions.find(o => o.kind === kind)!.key)
    }
    // Re-encode a private test recording as an older writer. The latest
    // build stamp gives no clue about the original public options.
    let original: ArchiveBase | undefined, prior: ArchiveBase | undefined
    const steps = (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
    for (const { rev, frame } of steps) {
      const saved = readStored(frame)
      original = expandArchive(saved, rev, original)
      const state = structuredClone(original.state)
      delete state.engine!.root.cardPoolVersion
      delete state.engine!.root.wire
      if (rev === m.head && clue === 'pending selection') delete state.engine!.resolution.selection!.constructed
      const { hash, delta, ...header } = saved
      header.build = !rev && clue === 'opening build'
        ? 'last-address/4-42ec14d8dfa3d1da9c6913c5df14bdca' : 'older-writer'
      const bytes = encodePosition(header, rev, state, prior)
      prior = expandArchive(readStored(bytes), rev, prior)
      await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [m.id, rev, bytes])
    }
    delete m.cardPoolVersion
    m.version = 'older-writer'
    await store.save(m)

    const cold = matchStore(db)
    await cold.requestRewind(await cold.get('matches', m.id), 'corp', steps.at(-1)!.parent)
    // The abandoned selection no longer exists. A second process must
    // still recover the same options from the saved match pin.
    const next = matchStore(db)
    const restored = await next.get('matches', m.id)
    assert.equal(restored.cardPoolVersion, earlyMarketingPool)
    const actions = async () => (await next.head(restored)).frame.corp.actions
    await next.move(restored, 'corp', (await actions()).find(o => o.kind === 'play')!.key)
    const menu = await actions()
    assert.ok(menu.some(o => o.id === 'corroder'))
    assert.ok(!menu.some(o => o.id === 'emp_device'))
  })
}
