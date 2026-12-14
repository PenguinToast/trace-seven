import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { decks } from '../../catalog.ts'
import { localServer, nextRevision, peerSeat, session } from './testServer.ts'
import { accountNodes } from './publicServer.ts'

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
  await db.query('BEGIN')
  try {
    await db.query("SELECT pg_advisory_xact_lock(hashtextextended(current_schema() || ':account:' || $1, 0))", [owner])
    await db.query('DELETE FROM sessions WHERE owner=$1', [owner])
    player.ws.send(JSON.stringify({ op: 'move', ...stamp(opening), key, id: 'revoked' }))
    const until = Date.now() + 4000
    while (!(await db.query(`SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT granted
      AND pg_backend_pid()=ANY(pg_blocking_pids(pid))`)).rowCount) {
      assert.ok(Date.now() < until, 'The move did not wait for the credential change')
      await delay(10)
    }
    await db.query('COMMIT')
  } catch (error) {
    await db.query('ROLLBACK')
    throw error
  }
  assert.equal((await closed)[0], 4001)
  const renewed = await peer('pilot')
  assert.deepEqual(stamp(await watch(renewed)), stamp(opening))
  assert.equal((await db.query("SELECT 1 FROM receipts WHERE id='revoked'")).rowCount, 0)
})

test('private seats on active replicas receive moves and resume the same command receipt after reconnect', { timeout: 45000 }, async t => {
  const { left, right, a, b } = await accountNodes(t)
  const corp = await left.peer('corp_player')
  const runner = await right.peer('run_player')
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  await Promise.all([
    corp.send('deck', { room, deck: decks['starter-corp'] }),
    runner.send('deck', { room, deck: decks['starter-runner'] }),
  ])
  await Promise.all([corp, runner].map(p => p.send('ready', { room, ready: true })))
  const { match, seats } = await corp.send('inspect', { room })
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
