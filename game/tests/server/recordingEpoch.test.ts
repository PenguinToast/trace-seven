import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { event, msg } from '../../engine/logMessages.ts'
import { archiveStep } from '../../server/boardStorage.ts'
import { matchStore } from '../../server/matchStore.ts'
import { deal } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

test('a recording rewrite refreshes both log readers and the base for the next move at the same revision', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const warm = matchStore(db)
  const seat = (owner: string) => ({ owner, name: owner, ready: true, deck: decks['starter-' + owner] })
  const m = await warm.create({ corp: seat('corp'), runner: seat('runner') }, 'Rewritten opening', { seed: 'epoch' })
  const before = (await warm.head(m)).frame.corp
  const keep = before.actions.find(a => a.kind === 'keep')!.key
  assert.deepEqual(await warm.matchLog(m, 'corp', m.head), before.log)
  const page = await warm.logPage(m, 'corp', m.head)

  // Change the visible history without advancing the branch, head or offer.
  const game = deal(m)
  const caption = event(msg('Opening deal'))
  game.log(caption)
  const expected = [...before.log, caption.raw]
  const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu(), build: m.version },
    { kind: 'opening' }, 0, undefined, game)
  const writer = matchStore(db)
  await writer.write(async () => {
    await writer.save({ ...m, recordingEpoch: 1 })
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [m.id, bytes])
  })

  await warm.write(async () => {
    const active = await warm.get('matches', m.id)
    const updated = await warm.logPage(active, 'corp', active.head)
    assert.notDeepEqual(updated, page)
    assert.deepEqual(updated, await matchStore(db).logPage(active, 'corp', active.head))
    assert.deepEqual(await warm.matchLog(active, 'corp', active.head), expected)
    assert.deepEqual((await warm.head(active)).frame.corp.log, expected)
    await warm.move(active, 'corp', keep)
  })
  const cold = matchStore(db)
  const resumed = await cold.get('matches', m.id)
  const next = await cold.head(resumed)
  assert.equal(next.projected, true)
  assert.equal(next.frame.runner.decision, 'runner')
  assert.deepEqual(next.frame.corp.log.slice(0, expected.length), expected)
  assert.deepEqual(await warm.matchLog(resumed, 'corp', resumed.head), next.frame.corp.log)
})
