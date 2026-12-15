import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import { guestLifetime, replayLifetime, sweepReplays } from '../../server/replayRetention.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, session, verifiedSignup } from './testServer.ts'

const setup = { side: 'corp', level: 0, deck: decks['starter-corp'], enemy: decks['starter-runner'] }

test('guest games renew on play; signup keeps live games and recordings without reviving expired games', async t => {
  const { a, b, left, right, db } = await accountNodes(t, { AI_DELAY: '60000' })
  const store = matchStore(db)
  const cookie = (await a('account')).guestCookie
  const guest = await left.browserGuest(cookie)
  const before = Date.now()
  const active = await guest.send('solo', setup)
  const finished = await guest.send('solo', setup)
  const expired = await guest.send('solo', setup, 'first-request')
  const m = await store.get('matches', finished)
  assert.ok(m.guestExpiresAt! >= before + guestLifetime && m.guestExpiresAt! <= Date.now() + guestLifetime)
  m.guestExpiresAt! -= 86400000
  await store.save(m)
  assert.equal((await session(finished).watch(guest)).brief.guestExpiresAt, m.guestExpiresAt)
  await session(finished).move(guest, 'concede')
  const end = (await session(finished).watch(guest)).brief
  assert.ok(end.guestExpiresAt! >= before + guestLifetime)
  assert.equal(end.replayExpiresAt, end.guestExpiresAt)

  await session(expired).move(guest, 'concede')
  const old = await store.get('matches', expired)
  old.guestExpiresAt = Date.now()
  await store.save(old)
  await assert.rejects(session(expired).watch(guest), /unavailable/)
  await assert.rejects(guest.send('solo', setup, 'first-request'), /unavailable/)
  const page = { query: '', status: 0, page: 0 }
  assert.deepEqual((await guest.send('matchHistory', page)).counts, [2, 1, 1, 0])

  const account = await b('register', { ...await verifiedSignup(db, 'NewPlayer'), password: 'Nights in New Angeles' }, cookie)
  assert.equal(account.status, 200)
  const player = await right.signed('NewPlayer', account.cookie)
  assert.equal((await session(active).watch(player)).brief.guestExpiresAt, undefined)
  const done = (await session(finished).watch(player)).brief
  assert.equal(done.guestExpiresAt, undefined)
  assert.ok(done.replayExpiresAt! >= before + replayLifetime)
  await assert.rejects(player.send('replay', { match: expired }), /unavailable/)
  assert.deepEqual((await player.send('matchHistory', page)).counts, [2, 1, 1, 0])

  assert.equal((await db.query("SELECT id FROM receipts WHERE result::json->>'guestMatch'=$1", [expired])).rowCount, 2)
  // The unclaimed guest result is already due. The claimed Skirmish is
  // still inside its independent 30-day window.
  await store.write(() => sweepReplays(db))
  for (const table of ['matches', 'steps', 'decisions'])
    assert.equal((await db.query('SELECT id FROM ' + table + ' WHERE id=$1', [expired])).rowCount, 0)
  assert.equal((await db.query("SELECT id FROM receipts WHERE result::json->>'guestMatch'=$1", [expired])).rowCount, 0)
  assert.equal((await db.query('SELECT id FROM matches')).rowCount, 2)
  assert.deepEqual((await session(finished).watch(player)).brief, done)
  assert.equal((await session(active).watch(player)).brief.guestExpiresAt, undefined)
})

test('local guests can restart expired puzzles; undated legacy games keep their lifetime', async t => {
  const { browserGuest, db } = await localServer(t)
  const store = matchStore(db)
  const guest = await browserGuest('', 'a')
  const legacy = await guest.send('solo', setup)
  const old = await store.get('matches', legacy)
  delete old.guestExpiresAt
  await store.save(old)
  await session(legacy).move(guest, 'concede')
  assert.equal((await session(legacy).watch(guest)).brief.guestExpiresAt, undefined)

  const puzzle = { puzzle: 'pocket-change' }
  const first = await guest.send('solo', puzzle)
  assert.equal(await guest.send('solo', puzzle), first)
  const attempt = await store.get('matches', first)
  assert.ok(attempt.guestExpiresAt! > Date.now())
  attempt.guestExpiresAt = Date.now()
  await store.save(attempt)
  const next = await guest.send('solo', puzzle)
  assert.notEqual(next, first)
  await store.write(() => sweepReplays(db))
  assert.equal((await db.query("SELECT id FROM receipts WHERE result::json->>'guestMatch'=$1", [first])).rowCount, 0)
  await session(next).watch(guest)
  await session(legacy).watch(guest)
})
