import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import type { Client } from 'pg'
import { decks } from '../../catalog.ts'
import { localServer, nextRevision, peerSeat, session, type Peer } from './testServer.ts'
import { accountNodes } from './publicServer.ts'

async function blockedWriter(db: Client, lock: 'advisory' | 'transactionid' | 'relation', blocker?: number) {
  const until = Date.now() + 4000
  for (;;) {
    const { rows } = await db.query<{ pid: number }>(`SELECT pid FROM pg_locks WHERE locktype=$1 AND NOT granted
      AND coalesce($2,pg_backend_pid())=ANY(pg_blocking_pids(pid))`, [lock, blocker])
    if (rows.length) return rows[0].pid
    assert.ok(Date.now() < until, `The move did not wait for the ${lock} lock`)
    await delay(10)
  }
}

async function startTable(corp: Peer, runner: Peer) {
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  await Promise.all([
    corp.send('deck', { room, deck: decks['starter-corp'] }),
    runner.send('deck', { room, deck: decks['starter-runner'] }),
  ])
  await Promise.all([corp, runner].map(p => p.send('ready', { room, ready: true })))
  return corp.send('inspect', { room })
}

const deal = { side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'] }

test('disconnect during start authorization still commits once ahead of a retry on another replica', { timeout: 30000 }, async t => {
  const { db, left, right } = await accountNodes(t, { AI_DELAY: '60000' })
  const pilot = await left.peer('pilot')
  const { connectionId } = JSON.parse(String((await once(pilot.ws, 'message'))[0]))
  const retry = await right.signed('pilot', pilot.cookie)
  // Let the replacement finish its startup receipt sweep before we lock the table.
  await retry.send('roomDefaults')
  const body = { ...deal, connectionId }
  const id = 'start-in-flight'
  // Reproduce a socket closing after authorization has begun but before
  // the writer gets back the session and receipt lookup.
  await db.query('BEGIN')
  let replay: Promise<string>
  try {
    await db.query('LOCK TABLE receipts IN ACCESS EXCLUSIVE MODE')
    pilot.ws.send(JSON.stringify({ op: 'solo', ...body, id }))
    const first = await blockedWriter(db, 'relation')
    const closed = once(pilot.ws, 'close')
    pilot.ws.close()
    await closed
    replay = retry.send('solo', body, id)
    await blockedWriter(db, 'advisory', first)
  } finally {
    await db.query('ROLLBACK')
  }
  const match = await replay
  assert.deepEqual((await db.query('SELECT id FROM matches')).rows, [{ id: match }])
  assert.equal((await db.query('SELECT 1 FROM game_start_guards')).rowCount, 1)
  assert.equal((await session(match).watch(retry)).brief.id, match)
})

test('only the original login can recover an undelivered start, and eviction cannot deal a second board', async t => {
  const { db, left, right } = await accountNodes(t, { AI_DELAY: '60000' })
  const pilot = await left.peer('pilot')
  const { connectionId } = JSON.parse(String((await once(pilot.ws, 'message'))[0]))
  const body = { ...deal, connectionId }
  const id = 'new-deal'
  pilot.ws.close()
  const other = await right.peer('other')
  await assert.rejects(other.send('solo', body, id), /confirm the previous request/)
  const newLogin = await right.peer('pilot')
  await assert.rejects(newLogin.send('solo', body, id), /confirm the previous request/)
  const a = await left.signed('pilot', pilot.cookie)
  const b = await right.signed('pilot', pilot.cookie)
  await assert.rejects(a.send('solo', { ...body, connectionId: randomUUID() }, id), /confirm the previous request/)
  const [one, two] = await Promise.all([a.send('solo', body, id), b.send('solo', body, id)])
  assert.equal(one, two)
  await assert.rejects(b.send('solo', { ...body, side: 'runner' }, id), /Request ID already used/)
  assert.equal((await db.query('DELETE FROM receipts WHERE id=$1', [id])).rowCount, 1)
  await assert.rejects(a.send('solo', body, id), /confirm the previous request/)
  assert.deepEqual((await db.query('SELECT id FROM matches')).rows, [{ id: one }])
  // A failed validation must also roll back the guard.
  await assert.rejects(a.send('solo', { ...body, side: 'invalid' }, 'bad'))
  assert.equal((await db.query('SELECT 1 FROM game_start_guards')).rowCount, 1)
})

test('a lost guest puzzle start reuses its attempt and quota, but reconnect cannot cast a multiplayer vote', async t => {
  const { db, a, left, right } = await accountNodes(t)
  const cookie = (await a('account')).guestCookie
  const guest = await left.browserGuest(cookie)
  const { connectionId } = JSON.parse(String((await once(guest.ws, 'message'))[0]))
  const request = { connectionId, puzzle: 'third-from-the-top' }
  const retry = await right.browserGuest(cookie)
  const puzzle = await retry.send('solo', request, 'puzzle')
  assert.equal(await guest.send('solo', request, 'puzzle'), puzzle)
  assert.equal(await retry.send('solo', request, 'reopen'), puzzle)
  assert.deepEqual((await db.query("SELECT attempts FROM account_attempts WHERE pool='guest'")).rows, [{ attempts: 1 }])

  const host = await left.peer('host')
  const hello = JSON.parse(String((await once(host.ws, 'message'))[0]))
  const rival = await right.peer('rival')
  const { match } = await startTable(host, rival)
  const game = session(match)
  await game.move(host, 'concede')
  const vote = { ...game.stamp(await game.watch(host)), connectionId: hello.connectionId }
  const rejoined = await right.signed('host', host.cookie)
  await assert.rejects(rejoined.send('rematch', vote, 'vote'), /confirm the previous request/)
  assert.deepEqual(JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [match])).rows[0].data).votes, [])
})

test('an accepted move survives disconnect and an early retry on another pod advances the board once', { timeout: 30000 }, async t => {
  const { db, left, right } = await accountNodes(t)
  const pilot = await left.peer('pilot')
  const { connectionId } = JSON.parse(String((await once(pilot.ws, 'message'))[0]))
  assert.ok(connectionId)
  const opponent = await right.peer('opponent')
  const { match } = await startTable(pilot, opponent)
  const { watch, stamp } = session(match)
  const opening = await watch(pilot)
  const move = { ...stamp(opening), key: opening.view.actions.find(a => a.kind === 'keep')!.key, connectionId }
  const retry = await right.signed('pilot', pilot.cookie)
  await watch(retry)
  // Hold the first writer after it takes the receipt lock. Release it only
  // once the second writer is waiting for that uncommitted receipt.
  await db.query('BEGIN')
  const delivered = nextRevision(opponent.ws, match, 1)
  let replayed: Promise<number>
  try {
    await db.query('SELECT 1 FROM matches WHERE id=$1 FOR UPDATE', [match])
    pilot.ws.send(JSON.stringify({ op: 'move', ...move, id: 'keep' }))
    const first = await blockedWriter(db, 'transactionid')
    const disconnected = once(pilot.ws, 'close')
    pilot.ws.close()
    await disconnected
    replayed = retry.send('move', move, 'keep')
    await blockedWriter(db, 'advisory', first)
  } finally {
    await db.query('ROLLBACK')
  }
  assert.equal(await replayed, 1)
  assert.equal((await delivered).brief.side, 'runner')
  assert.equal((await watch(retry)).brief.revision, 1)
})

test('two reconnects can recover an undelivered decision once, even when the receipt is later pruned', async t => {
  const { db, left, right } = await accountNodes(t)
  const pilot = await left.peer('pilot')
  const { connectionId } = JSON.parse(String((await once(pilot.ws, 'message'))[0]))
  assert.ok(connectionId)
  const opponent = await right.peer('opponent')
  const { match } = await startTable(pilot, opponent)
  const { watch, stamp } = session(match)
  const opening = await watch(pilot)
  const move = { ...stamp(opening), key: opening.view.actions.find(a => a.kind === 'keep')!.key, connectionId }
  pilot.ws.close()
  const first = await left.signed('pilot', pilot.cookie)
  const hello = JSON.parse(String((await once(first.ws, 'message'))[0]))
  const retries = [first, await right.signed('pilot', pilot.cookie)]
  const delivered = nextRevision(opponent.ws, match, 1)
  assert.deepEqual(await Promise.all(retries.map(p => p.send('move', move, 'missed'))), [1, 1])
  const current = await delivered
  assert.equal(current.brief.revision, 1)
  assert.equal((await db.query("DELETE FROM receipts WHERE id='missed'")).rowCount, 1)
  await assert.rejects(retries[0].send('move', move, 'missed'), /board changed/)

  // An off-turn toggle can commit without advancing the board. Losing
  // its receipt must never toggle it back on a reconnect.
  const toggle = { ...stamp(current), key: 'hold', connectionId: hello.connectionId }
  assert.ok(toggle.connectionId)
  await retries[0].send('move', toggle, 'setting')
  const held = (await watch(retries[0])).view.holding
  assert.notEqual(held, opening.view.holding)
  assert.equal((await db.query("DELETE FROM receipts WHERE id='setting'")).rowCount, 1)
  await assert.rejects(retries[1].send('move', toggle, 'setting'), /confirm the previous request/)
  assert.equal((await watch(retries[1])).view.holding, held)
  assert.equal((await db.query('SELECT 1 FROM decisions')).rowCount, 1)
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE id IN ('missed','setting')")).rowCount, 0)
})

test('session expiry after disconnect still rolls back an accepted move and its receipt', { timeout: 20000 }, async t => {
  const { db, peer, signed } = await localServer(t, { AI_DELAY: '60000' })
  const pilot = await peer('pilot')
  const match = await pilot.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const { watch, stamp } = session(match)
  const opening = await watch(pilot)
  const key = opening.view.actions.find(a => a.kind === 'keep')!.key
  const { owner } = peerSeat('pilot')
  await db.query("UPDATE sessions SET expires=now()+interval '5 seconds' WHERE owner=$1", [owner])
  const device = await signed('pilot', pilot.cookie)
  await db.query('BEGIN')
  try {
    // Let the receipt lookup and board save finish, then pause receipt
    // insertion. Closing the socket cancels its normal expiry timer.
    await db.query('LOCK TABLE receipts IN SHARE MODE')
    device.ws.send(JSON.stringify({ op: 'move', ...stamp(opening), key, id: 'expiring' }))
    await blockedWriter(db, 'relation')
    const closed = once(device.ws, 'close')
    device.ws.close()
    await closed
    await db.query('SELECT pg_sleep_until(expires) FROM sessions WHERE owner=$1', [owner])
  } finally {
    await db.query('ROLLBACK')
  }
  const renewed = await peer('pilot')
  assert.deepEqual(stamp(await watch(renewed)), stamp(opening))
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE id='expiring'")).rowCount, 0)
})

test('failed board delivery confirms the saved move and reconnects only the affected table', { timeout: 15000 }, async t => {
  const game = await localServer(t, { AI_DELAY: '60000' })
  const pilot = await game.peer('pilot'), unrelated = await game.peer('unrelated')
  const match = await pilot.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const { watch, stamp } = session(match)
  const opening = await watch(pilot)
  const move = { ...stamp(opening), key: opening.view.actions.find(a => a.kind === 'keep')!.key }
  // Authorization succeeds for the move. Once its receipt exists, fail
  // both the initial broadcast and the fresh read used to repair it.
  await game.db.query(`ALTER TABLE sessions RENAME TO saved_sessions;
    CREATE FUNCTION check_delivery() RETURNS boolean LANGUAGE plpgsql AS $$
      BEGIN
        IF EXISTS (SELECT FROM receipts WHERE id='keep') THEN RAISE EXCEPTION 'delivery unavailable'; END IF;
        RETURN TRUE;
      END $$;
    CREATE VIEW sessions AS SELECT * FROM saved_sessions WHERE check_delivery()`)
  const closed = once(pilot.ws, 'close')
  assert.equal(await pilot.send('move', move, 'keep'), 1)
  assert.equal((await closed)[0], 1012)
  await game.db.query('DROP VIEW sessions; ALTER TABLE saved_sessions RENAME TO sessions')
  const resumed = await game.signed('pilot', pilot.cookie)
  assert.equal(await resumed.send('move', move, 'keep'), 1)
  assert.equal((await watch(resumed)).brief.revision, 1)
  assert.equal(unrelated.ws.readyState, unrelated.ws.OPEN)
})

test('a move waiting on a credential change sees the revocation even without a socket notification', {
  timeout: 15000,
}, async t => {
  const { db, peer } = await localServer(t, { AI_DELAY: '60000' })
  const player = await peer('pilot')
  const match = await player.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const { watch, stamp } = session(match)
  const opening = await watch(player)
  const key = opening.view.actions.find(a => a.kind === 'keep')!.key
  const { owner } = peerSeat('pilot')
  const closed = once(player.ws, 'close')
  // A stale socket must be rejected even if a valid request holds this lock.
  await db.query("SELECT pg_advisory_lock(hashtextextended(current_schema() || ':receipts:' || $1,0))", [owner])
  await db.query('BEGIN')
  try {
    await db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account:' || $1, 0))", [owner])
    await db.query('DELETE FROM sessions WHERE owner=$1', [owner])
    player.ws.send(JSON.stringify({ op: 'move', ...stamp(opening), key, id: 'revoked' }))
    await blockedWriter(db, 'advisory')
    await db.query('COMMIT')
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
  assert.equal((await closed)[0], 4001)
  await db.query("SELECT pg_advisory_unlock(hashtextextended(current_schema() || ':receipts:' || $1,0))", [owner])
  const renewed = await peer('pilot')
  assert.deepEqual(stamp(await watch(renewed)), stamp(opening))
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE id='revoked'")).rowCount, 0)
})

test('private seats on active replicas receive moves and resume the same command receipt after reconnect', { timeout: 45000 }, async t => {
  const { left, right, a, b } = await accountNodes(t)
  const corp = await left.peer('corp_player')
  const runner = await right.peer('run_player')
  const { match, seats } = await startTable(corp, runner)
  assert.ok(match)
  assert.ok(seats.corp.online && seats.runner.online)
  const { watch, stamp } = session(match)
  const state = await watch(corp)
  const move = { ...stamp(state), key: state.view.actions.find(a => a.kind === 'keep')!.key }
  const id = randomUUID()
  const advance = nextRevision(runner.ws, match, state.brief.revision + 1)
  const receipt = await corp.send('move', move, id)
  const delivered = await advance
  assert.deepEqual(state.decklist, decks['starter-corp'].cards)
  assert.deepEqual(delivered.decklist, decks['starter-runner'].cards)
  for (const { view } of [state, delivered]) {
    assert.equal(view.corp.deckOrder, undefined)
    assert.equal(view.runner.deckOrder, undefined)
  }
  assert.equal(delivered.brief.side, 'runner')
  assert.equal(delivered.brief.revision, receipt)
  assert.ok(delivered.view.corp.hand.length && delivered.view.corp.hand.every(card => !card.id))
  const corpUpdate = nextRevision(corp.ws, match, receipt + 1)
  await runner.send('move', { ...stamp(delivered), key: delivered.view.actions.find(a => a.kind === 'keep')!.key })
  const confirmed = await corpUpdate
  assert.ok(confirmed.view.runner.hand.length && confirmed.view.runner.hand.every(card => !card.id))

  const departed = once(corp.ws, 'close')
  corp.ws.close()
  await departed
  const restored = await right.signed('corp_player', corp.cookie)
  assert.deepEqual(await watch(restored), confirmed)
  assert.equal(await restored.send('move', move, id), receipt)
  assert.equal((await watch(restored)).brief.revision, receipt + 1)
  await assert.rejects(restored.send('move', { ...move, key: 'concede' }, id))
  const secondDevice = await left.signed('corp_player', corp.cookie)
  const message = { match, text: 'Both devices retried the same chat.' }
  const messageId = randomUUID()
  const answers = await Promise.all([restored, secondDevice].map(p => p.send('chat', message, messageId)))
  assert.deepEqual(answers, [1, 1])
  const chat = (await watch(runner)).chat!
  assert.deepEqual(chat, [{ side: 'corp', n: 1, text: message.text, name: 'corp_player', at: chat[0].at }])
  assert.equal((await watch(secondDevice)).chat?.[0].mine, true)
  const impostor = await left.signed('corp_player', runner.cookie)
  assert.equal((await once(impostor.ws, 'close'))[0], 4001)
  const revoked = once(runner.ws, 'close')
  assert.equal((await a('logout', { user: 'run_player' }, runner.cookie)).status, 200)
  assert.equal((await revoked)[0], 4001)
  assert.equal((await b('account', undefined, runner.cookie)).value.user, null)
  assert.equal((await watch(restored)).brief.side, 'corp')
})
