import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import { migrateSaves } from '../../server/migrateSaves.ts'
import { deal, decode, type Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

async function oldSave(db: pg.Client, finished = false) {
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Old save', { level: 1, seed: 'save-migration' })
  const keep = async (side: 'corp' | 'runner') => {
    const view = (await store.head(m)).frame[side]
    await store.move(m, side, view.actions.find(a => a.kind === 'keep')!.key)
  }
  await keep('corp')
  await store.move(m, 'runner', 'hold')
  await store.requestRewind(m, 'corp', 1)
  await keep('runner')
  const credit = (await store.head(m)).frame.corp.actions.find(a => a.kind === 'credit')!
  await store.move(m, 'corp', credit.key)
  await store.move(m, 'corp', 'funding')
  if (finished) await store.move(m, 'corp', 'concede')
  m.version = 'previous'
  await store.save(m)

  // The first three inputs are positional. Later moves have semantic
  // choices and routes, but no private digests. Revision 2 was discarded.
  const saved = async () => (await db.query<Step & { data: string; decision: string }>(`
    SELECT s.*, m.data, row_to_json(d)::text AS decision FROM steps s
    JOIN matches m USING(id) LEFT JOIN decisions d USING(id,rev)
    WHERE s.id=$1 ORDER BY rev`, [m.id])).rows
  for (const row of await saved()) {
    if (!row.frame.length) continue
    const { frame, menu } = decode(row)
    const move = row.key && JSON.parse(row.key)
    const key = !move ? null : row.rev <= 5 ? move.key : JSON.stringify({ key: move.key, input: move.input })
    // Older action menus didn't quote install prices. A fresh offer at a
    // rewind target must not invalidate the recorded Gain 1 credit key.
    if (finished && row.rev === 4) {
      assert.ok(frame.corp.actions.some(a => a.creditCost !== undefined))
      for (const action of frame.corp.actions) delete action.creditCost
    }
    const payload = deflateSync(JSON.stringify(row.rev < 5 ? frame : { frame, menu }))
    await db.query('UPDATE steps SET frame=$3,key=$4 WHERE id=$1 AND rev=$2', [m.id, row.rev, payload, key])
  }
  return { id: m.id, saved }
}

test('migrating a finished fork preserves its replays and lets the player reopen a positional decision', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const { id, saved } = await oldSave(db, true)
  const replays = async () => {
    const reader = matchStore(db)
    const m = await reader.get('matches', id)
    return Promise.all([reader.replay(m, 'corp', 'corp'), reader.replay(m, 'runner', 'runner')])
  }
  const before = await saved(), original = await replays()
  const preview = await migrateSaves(db, { apply: false })
  assert.equal(preview.eligible, 1)
  assert.equal(preview.migrated, 0)
  assert.deepEqual(await saved(), before)
  assert.equal((await migrateSaves(db, { apply: true })).migrated, 1)
  const after = await saved()
  const metadata = ({ frame, key, ...rest }: typeof before[number]) => rest
  assert.deepEqual(after.map(metadata), before.map(metadata))
  assert.deepEqual(after[2], before[2])
  assert.deepEqual(await replays(), original)
  for (const row of after) {
    if (!row.frame.length) continue
    assert.match(decode(row).digest!, /^2:/)
    if (!row.rev) continue
    const move = JSON.parse(row.key)
    assert.ok(move.input)
    assert.equal(move.parentDigest, decode(after.find(r => r.rev === row.parent)!).digest)
  }
  assert.equal((await migrateSaves(db, { apply: true })).eligible, 0)
  assert.deepEqual(await saved(), after)

  const fresh = matchStore(db)
  const reopened = await fresh.get('matches', id)
  await fresh.requestRewind(reopened, 'corp', 4)
  assert.equal(reopened.winner, undefined)
  await fresh.requestRewind(reopened, 'corp', 1)
  const mulligan = original[1].views[1].actions.find(a => a.kind === 'mulligan')!
  await fresh.move(reopened, 'runner', mulligan.key)
  assert.equal((await fresh.head(reopened)).frame.corp.decision, 'corp')
})

test('a divergent balance or misidentified positional move blocks only its own save', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const bad = await oldSave(db)
  const wrongKey = await oldSave(db)
  await oldSave(db)
  const { frame } = decode((await bad.saved())[1])
  frame.runner.corp.credits++
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [bad.id, deflateSync(JSON.stringify(frame))])
  // The resulting balance would match if a migration blindly played the
  // modern key. The recorded offer gave that key a different meaning.
  const offer = decode((await wrongKey.saved()).find(r => r.rev === 4)!).frame
  for (const { actions } of [offer.corp, offer.omni!]) {
    const credit = actions.findIndex(a => a.kind === 'credit')
    const draw = actions.findIndex(a => a.kind === 'draw')
    const previous = actions[credit]
    actions[credit] = { ...actions[draw], key: previous.key }
    actions[draw] = { ...previous, key: actions[draw].key }
  }
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=4', [wrongKey.id, deflateSync(JSON.stringify(offer))])
  const before = await bad.saved(), originalOffer = await wrongKey.saved()
  assert.equal((await migrateSaves(db, { apply: false })).blocked, 2)
  const result = await migrateSaves(db, { apply: true })
  assert.equal(result.blocked, 2)
  assert.equal(result.migrated, 1)
  assert.deepEqual(await bad.saved(), before)
  assert.deepEqual(await wrongKey.saved(), originalOffer)
})

test('a migrated pending offer keeps its original button order even after spectators were disabled', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const m = await writer.create({
    corp: { owner: 'corp', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'runner', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Older offer', { room: 'table', spectators: true, seed: 'old-offer' })
  const old = deal(m)
  old.restoreMenu(old.menu().reverse())
  const frame = old.frame()
  const mulligan = frame.corp.actions[0]
  assert.equal(mulligan.kind, 'mulligan')
  assert.ok(frame.spectator)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0',
    [m.id, deflateSync(JSON.stringify({ frame, menu: old.menu() }))])
  m.version = 'previous'
  m.spectators = false
  await writer.save(m)

  assert.equal((await migrateSaves(db, { apply: true })).migrated, 1)
  const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1', [m.id])
  assert.deepEqual(decode(rows[0]).frame, JSON.parse(JSON.stringify(frame)))
  const fresh = matchStore(db)
  const match = await fresh.get('matches', m.id)
  const live = (await fresh.displayHead(match)).frame
  assert.equal(live.spectator, undefined)
  assert.equal(live.corp.actions[0].key, mulligan.key)
  await fresh.move(match, 'corp', mulligan.key)
  assert.notDeepEqual((await fresh.head(match)).frame.corp.corp.hand, frame.corp.corp.hand)
})

test('a player holding the match lock defers migration until a fresh pass', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  await db.query("SET lock_timeout = '1s'")
  const { id, saved } = await oldSave(db)
  const before = await saved()
  const player = new pg.Client({ connectionString: url })
  await player.connect()
  try {
    await player.query('BEGIN')
    await player.query('SELECT id FROM matches WHERE id=$1 FOR UPDATE', [id])
    const result = await migrateSaves(db, { apply: true })
    assert.equal(result.busy, 1)
    assert.equal(result.migrated, 0)
    assert.deepEqual(await saved(), before)
  } finally {
    await player.end()
  }
  assert.equal((await migrateSaves(db, { apply: true })).migrated, 1)
})

test('expired guest saves and expired results awaiting cleanup remain untouched', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const guest = await oldSave(db), result = await oldSave(db, true)
  await store.save({ ...await store.get('matches', guest.id), guestExpiresAt: 1 })
  await store.save({ ...await store.get('matches', result.id), replayExpiresAt: 1 })
  const before = await guest.saved(), finished = await result.saved()
  const counts = await migrateSaves(db, { apply: true })
  assert.equal(counts.skipped, 2)
  assert.deepEqual(await guest.saved(), before)
  assert.deepEqual(await result.saved(), finished)
})

test('the implicit chapter-one deal becomes an explicit setup only when the old recording agrees', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  async function chapter(hand: string[]) {
    const m = await store.create({
      corp: { owner: 'AI', name: 'Corp', ready: true, deck: decks['starter-corp'] },
      runner: { owner: 'player', name: 'Runner', ready: true, deck: decks['starter-runner'] },
    }, 'First edition', { chapter: 1, seed: 'lesson1', level: 1, setup: { runner: { hand } } })
    const { frame } = await store.head(m)
    m.version = 'last-address/1-a40dacf0a04711ed'
    delete m.setup
    await store.save(m)
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, deflateSync(JSON.stringify(frame))])
    return m.id
  }
  const hand = ['sure_gamble', 'cleaver', 'unity']
  const good = await chapter(hand), bad = await chapter(['jailbreak', 'cleaver', 'unity'])
  const result = await migrateSaves(db, { apply: true })
  assert.equal(result.migrated, 1)
  assert.equal(result.blocked, 1)
  const fresh = matchStore(db)
  assert.equal((await fresh.get('matches', bad)).setup, undefined)
  const match = await fresh.get('matches', good)
  assert.deepEqual(match.setup, { runner: { hand } })
  const keep = (await fresh.head(match)).frame.corp.actions.find(a => a.kind === 'keep')!
  await fresh.move(match, 'corp', keep.key)
  assert.deepEqual((await fresh.head(match)).frame.runner.runner.hand.slice(0, 3).map(c => c.id), hand)
})

test('a positional recording can stop at a priority window that Smart now skips', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const m = await store.create({
    corp: { owner: 'corp', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Priority', { seed: 'timing' })
  const game = deal(m)
  const frame = () => deflateSync(JSON.stringify(game.frame()))
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, frame()])
  for (const side of ['corp', 'runner'] as const) {
    const keep = game.project(side).actions.findIndex(a => a.kind === 'keep')
    const key = game.wireKey(keep)
    if (side === 'corp') game.apply(side, key)
    else game.resume(side, { choice: game.menu()[keep], route: [['corp/start-window', true]] })
    await db.query('INSERT INTO steps VALUES ($1,$2,$3,$4,$5,$6)', [m.id, m.head + 1, m.head, side, key, frame()])
    m.head++
    m.revision++
  }
  await store.save(m)
  assert.equal((await migrateSaves(db, { apply: true })).migrated, 1)
  const row = (await db.query('SELECT key FROM steps WHERE id=$1 AND rev=2', [m.id])).rows[0]
  assert.deepEqual(JSON.parse(row.key).input.route, [['corp/start-window', true]])
  const fresh = matchStore(db)
  const current = await fresh.get('matches', m.id)
  await fresh.move(current, 'corp', game.project('corp').actions.find(a => a.kind === 'continue')!.key)
  assert.equal((await fresh.head(current)).frame.corp.phase, 'action')
})
