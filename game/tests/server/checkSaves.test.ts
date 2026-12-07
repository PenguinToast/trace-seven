import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { checkSaves } from '../../server/checkSaves.ts'
import { matchStore } from '../../server/matchStore.ts'
import { archiveStep } from '../../server/boardStorage.ts'
import { legacyOffer } from './legacyRecording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

test('save preflight checks active branches, counts changed offers and leaves every recording intact', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const create = () => store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Private table', { level: 1 })

  const active = await create()
  await store.move(active, 'corp', 'hold')
  await store.requestRewind(active, 'corp', 0)
  await store.move(active, 'corp', 'funding')

  // The next move and final board still match. Only a full branch check
  // detects that the opening digest attached to the move is wrong.
  const badAncestor = await create()
  await store.move(badAncestor, 'corp', 'hold')
  await db.query(`UPDATE steps SET key=jsonb_set(key::jsonb,'{parentDigest}','"wrong"')::text
    WHERE id=$1 AND rev=1`, [badAncestor.id])

  // A changed offer can be reissued after an upgrade. The same discrepancy
  // in a current build is a malformed save.
  for (const state of ['current', 'rewound', 'timing', 'previous', 'compatible']) {
    const game = await create()
    if (state === 'previous' || state === 'compatible') game.version = 'previous'
    if (state === 'rewound') game.revision++
    if (state === 'timing') game.pendingTiming = { side: 'runner', settings: { manualFunding: true } }
    await store.save(game)
    const offer = await legacyOffer(db, game.id, 0)
    // Only the order of semantic answers changed. Identical button text
    // must not authorize a different action at the same wire index.
    if (state !== 'compatible') offer.menu.reverse()
    const frame = archiveStep({ ...offer, build: game.version }, { kind: 'opening' }, 0).bytes
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, frame])
  }

  await store.move(await create(), 'corp', 'concede')
  await store.save({ ...await create(), guestExpiresAt: 1 })
  await store.save({ ...await create(), heistAbandoned: true })
  const saved = async () => (await db.query(`SELECT m.data, s.*, d.* FROM matches m
    JOIN steps s USING(id) LEFT JOIN decisions d USING(id,rev) ORDER BY m.id,s.rev`)).rows
  const before = await saved()
  assert.deepEqual(await checkSaves(db), { unchanged: 2, refreshed: 1, blocked: 4 })
  assert.deepEqual(await saved(), before)
})
