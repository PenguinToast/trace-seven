import assert from 'node:assert/strict'
import test from 'node:test'
import contracts from '../../server/progressContracts.json' with { type: 'json' }
import { decks } from '../../catalog.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { checkSaves } from '../../server/checkSaves.ts'
import { matchStore } from '../../server/matchStore.ts'
import { deal } from '../../server/recording.ts'
import { deflateSync } from 'node:zlib'
import { archiveStep, readStored } from '../../server/boardStorage.ts'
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
  // detects that the opening position hash is wrong.
  const badAncestor = await create()
  await store.move(badAncestor, 'corp', 'hold')
  const original = (await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=0', [badAncestor.id])).rows[0].frame
  const changed = { ...readStored(original), hash: 'a'.repeat(43) }
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [badAncestor.id,
    Buffer.concat([original.subarray(0, 3), deflateSync(JSON.stringify(changed))])])

  // Future shuffles and handles depend on the seed even when the saved
  // boards and pending offer are identical.
  await store.save({ ...await create(), seed: 'unrelated-deal' })

  // A known question and valid hash are insufficient if answering it
  // would require a pending effect that this build cannot resolve.
  const incompatible = await create()
  const live = deal(incompatible)
  const offer = await legacyOffer(db, incompatible.id, 0)
  live.decisionState().active = [{ owner: { card: 'retired-card' }, state: {} }]
  Object.assign(contracts.cards, { 'retired-card': {} })
  const unknown = archiveStep(offer, { kind: 'opening' }, 0, undefined, live)
  Reflect.deleteProperty(contracts.cards, 'retired-card')
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [incompatible.id, unknown.bytes])

  // A clean child must not hide a retired ability on a rewind target.
  // Recompute both position hashes so the failure requires interpreting it.
  const ancestor = await create()
  const originalGame = deal(ancestor)
  const opening = await legacyOffer(db, ancestor.id, 0)
  originalGame.decisionState().active = [{ owner: { mechanic: 'retired' }, state: {} }]
  Object.assign(contracts.mechanics, { retired: {} })
  const prior = archiveStep(opening, { kind: 'opening' }, 0, undefined, originalGame)
  Reflect.deleteProperty(contracts.mechanics, 'retired')
  originalGame.decisionState().active = []
  await store.move(ancestor, 'corp', 'hold')
  originalGame.apply('corp', 'hold')
  const next = archiveStep({ frame: originalGame.frame(false), menu: originalGame.menu(), build: opening.build },
    { kind: 'private', actor: 'corp' }, 1, prior.base, originalGame)
  await db.query('UPDATE steps SET frame=CASE WHEN rev=0 THEN $2::bytea ELSE $3::bytea END WHERE id=$1',
    [ancestor.id, prior.bytes, next.bytes])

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
    const frame = archiveStep({ ...offer, build: game.version }, { kind: 'opening' }, 0, undefined, deal(game)).bytes
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, frame])
  }

  await store.move(await create(), 'corp', 'concede')
  await store.save({ ...await create(), guestExpiresAt: 1 })
  await store.save({ ...await create(), heistAbandoned: true })
  const saved = async () => (await db.query(`SELECT m.data, s.*, d.* FROM matches m
    JOIN steps s USING(id) LEFT JOIN decisions d USING(id,rev) ORDER BY m.id,s.rev`)).rows
  const before = await saved()
  assert.deepEqual(await checkSaves(db), { unchanged: 2, refreshed: 1, blocked: 7 })
  // A second migration pass must catch the same unusable positions, even
  // when every position is already v3 and no writes are planned.
  const repeated = await backfillPlayback(db, { apply: true })
  assert.equal(repeated.invalid, 7)
  assert.equal(repeated.updated + repeated.needsBackfill, 0)
  assert.deepEqual(await saved(), before)
})
