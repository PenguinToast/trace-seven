import assert from 'node:assert/strict'
import test from 'node:test'
import { once } from 'node:events'
import { readTiming } from '../../server/accounts/timing.ts'
import { digest, secret } from '../../server/accounts/credentials.ts'
import { sweepTransient } from '../../server/receipts.ts'
import { accountNodes, publicOrigin } from './publicServer.ts'
import { googleTestConfig, googleTestProof } from './googleFixture.ts'
import { nextRevision, peerSeat, session, verifiedSignup } from './testServer.ts'

test('bogus sessions allocate no rename counters and guest capacity survives a full account pool', async t => {
  const { a, b, left, db } = await accountNodes(t)
  for (const call of [a, b, a])
    assert.equal((await call('display-name', { user: 'absent', username: 'attempt' }, '__Host-netrunner=' + secret())).status, 401)
  assert.equal((await db.query('SELECT 1 FROM account_attempts')).rowCount, 0)
  await db.query(`INSERT INTO account_attempts(bucket,expires,attempts)
    SELECT 'busy-' || n, now()+interval '10 minutes', 1 FROM generate_series(1,10000) n`)
  const guest = await left.browserGuest((await a('account')).guestCookie)
  assert.ok(await guest.send('solo', { puzzle: 'third-from-the-top' }))
  assert.equal((await db.query("SELECT 1 FROM account_attempts WHERE pool='guest'")).rowCount, 1)
})

test('anonymous password failures cannot lock out another network or an already linked Google identity', async t => {
  const config = googleTestConfig(publicOrigin)
  const { a, b, db } = await accountNodes(t, {
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret,
  })
  const email = 'player@gmail.com', password = 'station nineteen'
  const proof = () => googleTestProof(publicOrigin, 'player-subject', email)
  const user = await a('register', { ...await verifiedSignup(db, 'Player', email), password })
  assert.equal((await b('email', { password }, await proof())).status, 200)
  for (let i = 0; i < 13; i++) assert.equal((await a('login', { email })).status, 401)
  const bucket = digest('login:192.0.2.1:' + email)
  assert.equal((await db.query('SELECT 1 FROM account_attempts WHERE bucket=$1', [bucket])).rowCount, 0)
  assert.equal((await a('login', { email, password: 'wrong' })).status, 401)
  assert.equal((await db.query('UPDATE account_attempts SET attempts=12 WHERE bucket=$1', [bucket])).rowCount, 1)
  assert.equal((await b('login', { email, password })).status, 429)
  assert.equal((await b('login', { email, password }, '', '192.0.2.2')).value.accountId, user.value.accountId)
  assert.equal((await a('email', {}, await proof())).value.accountId, user.value.accountId)
})

test('a rename follows the live seat when a new player takes its old name', async t => {
  const { a, b, db, left, right } = await accountNodes(t)
  const password = 'station nineteen'
  const first = await a('register', { ...await verifiedSignup(db, 'Pilot'), password })
  const original = await left.signed('Pilot', first.cookie)
  const room = await original.send('room', { side: 'corp', format: 'starter' })
  const custom = await original.send('room', { side: 'corp', format: 'starter', title: 'Pilot’s table' })
  const rename = (user: string, username: string) => b('display-name', { user, username }, first.cookie)
  assert.equal((await rename('Pilot', 'Navigator')).status, 200)
  const second = await a('register', { ...await verifiedSignup(db, 'Pilot', 'other@example.org'), password })
  const runner = await right.signed('Pilot', second.cookie)
  await runner.send('join', { room, side: 'runner' })
  const waiting = await runner.send('inspect', { room })
  assert.equal(waiting.seats.corp.name, 'Navigator')
  assert.equal(waiting.seats.runner.name, 'Pilot')
  assert.equal(waiting.title, 'Navigator’s table')
  const corp = await left.signed('Navigator', first.cookie)
  assert.equal((await corp.send('inspect', { room: custom })).title, 'Pilot’s table')
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await runner.send('inspect', { room })
  const game = session(match)
  const start = await game.watch(runner)
  assert.equal(start.brief.opponent?.name, 'Navigator')
  const notice = nextRevision(runner.ws, match, start.brief.revision)
  assert.equal((await rename('Navigator', 'Captain')).status, 200)
  assert.equal((await notice).brief.opponent?.name, 'Captain')
  assert.equal((await game.watch(runner)).brief.title, 'Captain’s table')
})

test('old requests recover committed results across pods and fail closed after volume or time eviction', async t => {
  const { left, right, db } = await accountNodes(t)
  const player = await left.peer('player')
  const { connectionId } = JSON.parse(String((await once(player.ws, 'message'))[0]))
  assert.ok(connectionId)
  const body = { format: 'starter', side: 'corp', connectionId }
  const room = await player.send('room', body, 'first-room')
  const peer = await right.peer('player')
  assert.equal(await peer.send('room', body, 'first-room'), room)
  await db.query(`INSERT INTO receipts(owner,id,hash,result,created_at)
    SELECT owner, 'recent-'||n, hash, result, clock_timestamp() FROM receipts CROSS JOIN generate_series(1,511) n`)
  await player.send('room', body, 'last-room')
  assert.equal((await db.query('SELECT count(*)::int AS n FROM receipts')).rows[0].n, 512)
  await assert.rejects(peer.send('room', body, 'first-room'), /confirm the previous request/)
  await db.query("UPDATE receipts SET created_at=now()-interval '2 hours'")
  await db.query(`INSERT INTO game_start_guards(request,expires)
    SELECT 'old-'||n, now()-interval '1 hour' FROM generate_series(1,513) n`)
  assert.equal(await sweepTransient(db), true)
  assert.equal((await db.query('SELECT 1 FROM game_start_guards')).rowCount, 3)
  assert.equal(await sweepTransient(db), false)
  assert.equal((await db.query('SELECT 1 FROM game_start_guards')).rowCount, 2)
  await assert.rejects(peer.send('room', body, 'last-room'), /confirm the previous request/)
  assert.equal((await db.query('SELECT 1 FROM receipts')).rowCount, 0)
  assert.equal((await db.query('SELECT 1 FROM rooms')).rowCount, 2)
})

test('repeat free play and unready requests cannot accumulate no-op receipts', async t => {
  const { db, a, left, right } = await accountNodes(t, { AI_DELAY: '60000' })
  const guest = await left.browserGuest((await a('account')).guestCookie)
  const match = await guest.send('solo', { side: 'corp', runId: 'lessons', level: 0 })
  const { watch, stamp } = session(match)
  const body = { ...stamp(await watch(guest)), key: 'free-play' }
  await guest.send('move', body, 'free')
  await guest.send('move', body, 'free')
  await assert.rejects(guest.send('move', body), /already in free play/)
  const player = await right.peer('other')
  const room = await player.send('room', { format: 'starter', side: 'corp' })
  await assert.rejects(player.send('ready', { room, ready: false }), /already unready/)
  assert.equal((await db.query('SELECT 1 FROM receipts')).rowCount, 3)
})

test('off-turn preferences cannot invalidate a choice and survive a cold replay without extra frames', async t => {
  const { db, left, right } = await accountNodes(t)
  const corp = await left.peer('corp')
  let runner = await right.peer('runner')
  const room = await corp.send('room', { side: 'corp', format: 'starter' })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  const start = await watch(corp)
  const keep = start.view.actions.find(a => a.kind === 'keep')!.key
  const before = await watch(runner)
  assert.equal(before.view.actions.length, 0)
  const secondDevice = await left.peer('runner')
  const firstPreference = nextRevision(secondDevice.ws, match, start.brief.revision)
  let interruptions = 0
  corp.ws.on('message', data => {
    if (JSON.parse(String(data)).snapshot?.brief.id === match) interruptions++
  })
  await runner.send('move', { ...stamp(before), key: 'funding' })
  assert.equal((await firstPreference).view.manualFunding, true)
  for (const key of ['funding', 'hold', 'windows', 'stop/approach-ice/always'])
    assert.equal(await runner.send('move', { ...stamp(before), key }), start.brief.revision)
  assert.deepEqual((await watch(corp)).view, start.view)
  assert.equal(interruptions, 0)
  assert.equal((await db.query('SELECT 1 FROM steps')).rowCount, 1)
  assert.equal((await db.query('SELECT 1 FROM decisions')).rowCount, 0)
  // Off-turn preferences are already saved for new games, even though
  // the current engine must wait for the other seat's choice.
  assert.deepEqual(await readTiming(db, peerSeat(runner.token).owner, 'runner'),
    { manualWindows: true, stops: { 'approach-ice': 'always' } })
  const changed = (await watch(runner)).view
  assert.equal(changed.holding, true)
  assert.equal(changed.manualFunding, before.view.manualFunding)
  assert.equal(changed.manualWindows, true)
  assert.equal(changed.stops?.['approach-ice'], 'always')
  await corp.send('move', { ...stamp(start), key: keep })
  await right.restart()
  runner = await right.peer('runner')
  assert.equal((await watch(runner)).view.manualWindows, true)
  await move(runner, 'keep')
  assert.equal((await watch(runner)).view.stops?.['approach-ice'], 'always')
  assert.equal((await db.query('SELECT 1 FROM steps')).rowCount, 3)
})
