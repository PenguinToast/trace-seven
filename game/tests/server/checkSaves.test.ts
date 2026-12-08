import assert from 'node:assert/strict'
import test from 'node:test'
import contracts from '../../server/progressContracts.json' with { type: 'json' }
import { decks } from '../../catalog.ts'
import { registry } from '../../engine/api.ts'
import { planHeist } from '../../heist/model.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { checkSaves } from '../../server/checkSaves.ts'
import { matchStore } from '../../server/matchStore.ts'
import { deal } from '../../server/recording.ts'
import { deflateSync } from 'node:zlib'
import { archiveStep, readRecordings, readStored, unpack } from '../../server/boardStorage.ts'
import { legacyOffer, legacyWriter } from './legacyRecording.ts'
import { playableHistory, type Match } from '../../server/model.ts'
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
  Object.assign(registry, { 'retired-card': {} })
  let unknown
  try {
    unknown = archiveStep(offer, { kind: 'opening' }, 0, undefined, live)
  } finally {
    Reflect.deleteProperty(contracts.cards, 'retired-card')
    delete registry['retired-card']
  }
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
  assert.deepEqual(await checkSaves(db), { unchanged: 3, refreshed: 1, blocked: 7 })
  // A second migration pass must catch the same unusable positions, even
  // when every position is already v3 and no writes are planned.
  const repeated = await backfillPlayback(db, { apply: true })
  assert.equal(repeated.invalid, 7)
  assert.equal(repeated.updated + repeated.needsBackfill, 0)
  assert.deepEqual(await saved(), before)
})

test('a finished game protects its rewind line until play is permanently closed', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Rewind', { room: 'table' })
  const offer = await legacyOffer(db, m.id, 0)
  await store.move(m, 'corp', 'concede')
  const terminal = (await readRecordings(db, m.id, [m.head])).get(m.head)!
  assert.equal(terminal.frame.corp.winner, 'runner')
  const checked = async (blocked: number, unchanged = 0, refreshed = 0) => {
    assert.deepEqual(await checkSaves(db), { unchanged, refreshed, blocked })
    const rerun = await backfillPlayback(db, { apply: true })
    assert.equal(rerun.invalid, blocked)
    assert.equal(rerun.updated + rerun.needsBackfill, 0)
  }
  await checked(0, 1)
  // Two internally consistent rows. The result is intact in both cases.
  // A playable parent with an old offer must project and refresh. An absent
  // engine on a required parent must not pass as a finished recording.
  for (const engine of [deal(m), undefined]) {
    const start = archiveStep({ ...offer, build: 'earlier', menu: [...offer.menu].reverse() },
      { kind: 'opening' }, 0, undefined, engine)
    const last = archiveStep(terminal, terminal.playback!, m.head, start.base)
    await db.query('UPDATE steps SET frame=CASE WHEN rev=0 THEN $2::bytea ELSE $3::bytea END WHERE id=$1',
      [m.id, start.bytes, last.bytes])
    if (engine) await checked(0, 0, 1)
    else {
      await checked(1)
      const before = structuredClone(m)
      await assert.rejects(store.requestRewind(m, 'corp', 0), /incomplete/)
      assert.deepEqual(m, before)
    }
  }

  for (const restriction of [
    { shares: ['corp', 'runner'] }, { votes: ['corp', 'runner'] }, { replayRevealed: true },
    { shares: ['runner'], grantedView: 'runner' }, { guestExpiresAt: 1 }, { replayExpiresAt: 1 },
  ] satisfies Partial<Match>[]) {
    const final = { ...m, ...restriction }
    await store.save(final)
    await checked(0)
    await assert.rejects(store.requestRewind(final, 'corp', 0), /expired|unavailable|closed/)
  }
  // The old, unanswered sharing request grants no access by itself.
  await store.save({ ...m, shares: ['corp'] })
  await checked(1)
})

test('only permanently closed games can have no retained history', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const create = () => store.create({
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Retention', { level: 1 })
  const live = await create()
  const finished = await create()
  await store.move(finished, 'corp', 'concede')
  await db.query("UPDATE steps SET frame=''::bytea WHERE id=$1", [live.id])
  await db.query('DELETE FROM steps WHERE id=$1', [finished.id])
  const check = async (blocked: number) => {
    assert.equal((await checkSaves(db)).blocked, blocked)
    const stats = await backfillPlayback(db, { apply: true })
    assert.equal(stats.invalid, blocked)
    assert.equal(stats.scanned + stats.updated + stats.needsBackfill, 0)
  }
  await check(2)
  await store.save({ ...finished, replayExpired: true })
  await check(1)
  await store.save({ ...live, guestExpiresAt: 1 })
  await check(0)
})

test('pre-semantic recording gaps are explicit and never excuse a missing v2 digest', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'c', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Legacy', { level: 1 })
  const { frame } = await legacyOffer(db, m.id, 0)
  await store.move(m, 'corp', 'concede')
  await drain()
  const replace = (value: object) => db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=0',
    [deflateSync(JSON.stringify(value)), m.id])
  const { rows: [opening] } = await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=0', [m.id])
  await replace({ ...unpack(opening), digest: undefined })
  assert.equal((await checkSaves(db)).blocked, 1)
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  // A bare pre-envelope match is a recording without private rule state.
  await replace(frame)
  const last = (await readRecordings(db, m.id, [m.head])).get(m.head)!
  await db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=$3',
    [deflateSync(JSON.stringify(last.frame)), m.id, m.head])
  assert.equal((await checkSaves(db)).blocked, 0)
  const before = structuredClone(m)
  const cannotReopen = async () => {
    await assert.rejects(store.requestRewind(m, 'corp', 0), /reproduce|cannot resume/)
    assert.deepEqual(m, before)
    assert.equal((await store.get('matches', m.id)).head, before.head)
  }
  await cannotReopen()
  const migrated = await backfillPlayback(db, { apply: true })
  assert.equal(migrated.updated, 2)
  assert.equal(migrated.playbackOnly, 1)
  await cannotReopen()
  assert.deepEqual(await checkSaves(db), { unchanged: 0, refreshed: 0, blocked: 0 })
  const rerun = await backfillPlayback(db)
  assert.equal(rerun.invalid + rerun.needsBackfill, 0)
  assert.equal(rerun.playbackOnly, 1)
})

test('a Heist keeps only its eligible rewind window plus the active decision', () => {
  const m: Match = {
    id: 'raid', title: 'Heist', heist: planHeist('docklands_pass', 1, 1, 'warehouse'),
    seed: 'raid', at: 0, version: 'test', revision: 12, branch: 0, head: 12, freeRewind: { by: 'runner', to: 8 },
    votes: [], shares: [], memory: {}, seats: {
      corp: { owner: 'AI', name: 'Corp', ready: true },
      runner: { owner: 'r', name: 'Runner', ready: true },
    },
  }
  assert.deepEqual([5, 8, 10, 12, 14].filter(playableHistory(m)!.includes), [8, 10, 12])
  assert.deepEqual([8, 10, 12].filter(playableHistory({ ...m, freeRewind: undefined })!.includes), [12])
  assert.equal(playableHistory({ ...m, heistAbandoned: true }), undefined)
  assert.equal(playableHistory({ ...m, winner: 'runner' }), undefined)
})
