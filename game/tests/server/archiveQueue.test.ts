import assert from 'node:assert/strict'
import { once } from 'node:events'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { decks } from '../../catalog.ts'
import { archiveClient } from '../../server/archiveClient.ts'
import { localServer, peerSeat } from './testServer.ts'

const exitWorker = fileURLToPath(new URL('./exitArchiveWorker.ts', import.meta.url))

test('an archive reply cannot change owners during a concurrent read or shutdown', async t => {
  // The same client owns the single outstanding request in either mode.
  const mode = process.env.GAME_ARCHIVE_WORKER
  process.env.GAME_ARCHIVE_WORKER = '0'
  const archive = await archiveClient()
  if (mode === undefined) delete process.env.GAME_ARCHIVE_WORKER
  else process.env.GAME_ARCHIVE_WORKER = mode
  t.after(() => archive.close())
  const first = { op: 'adminReplay', wire: '{"op":"adminReplay","admin":false}', player: { owner: 'guest', user: null } } as const
  const second = { ...first, op: 'log', player: { owner: 'another', user: 'Another' } } as const
  const read = archive.run(first)
  const refused = assert.rejects(archive.run(second), /unavailable/)
  const closing = archive.close()
  assert.equal(archive.close(), closing)
  assert.deepEqual((await read).reply, { status: 'invalid', reason: 'Sign in to use this feature.' })
  await Promise.all([refused, closing])
  await assert.rejects(archive.run(second), /unavailable/)
})

test('the server never announces readiness if the archive worker exits during startup', { timeout: 15000 }, async t => {
  await assert.rejects(localServer(t, {
    GAME_ARCHIVE_WORKER: '1', TEST_ARCHIVE_EXIT_ON_START: '1',
  }, undefined, exitWorker), /Test server failed to boot/)
})

test('a lost worker fails only its current read and the next request starts a new reader', { timeout: 15000 }, async t => {
  const game = await localServer(t, { GAME_ARCHIVE_WORKER: '1' }, undefined, exitWorker)
  const player = await game.peer('Reader')
  const match = await player.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  await assert.rejects(player.send('history', { match }), /Could not apply/)
  const board = await player.send('watch', { match })
  assert.equal(board.brief.id, match)
  assert.ok(Array.isArray((await player.send('history', { match })).history))
})

test('a blocked archive read keeps socket order while another player can commit', { timeout: 15000 }, async t => {
  const game = await localServer(t)
  const player = await game.peer('Reader')
  const other = await game.peer('Other')
  const match = await player.send('solo', {
    side: 'corp', level: 1, deck: decks['starter-corp'], enemy: decks['starter-runner'],
  })
  const replies: string[] = []
  await game.db.query('BEGIN; LOCK TABLE decisions IN ACCESS EXCLUSIVE MODE')
  const history = player.send('history', { match }).then(() => { replies.push('history') })
  const speed = player.send('playSpeed', { speed: 1 }).then(() => { replies.push('speed') })
  try {
    const deadline = Date.now() + 4000
    while (!(await game.db.query(`SELECT 1 FROM pg_locks WHERE relation='decisions'::regclass
      AND NOT granted AND pg_backend_pid() = ANY(pg_blocking_pids(pid))`)).rowCount) {
      assert.ok(Date.now() < deadline, 'History did not reach the recording')
      await delay(10)
    }
    // The second frame on Reader must not reserve the game queue while it waits.
    const room = await Promise.race([
      other.send('room', { format: 'starter', side: 'corp', private: false }),
      delay(3000, undefined, { ref: false }),
    ])
    assert.ok(room, 'A blocked reader stalled an unrelated write')
    assert.deepEqual(replies, [])
  } finally {
    await game.db.query('ROLLBACK')
  }
  await Promise.all([history, speed])
  assert.deepEqual(replies, ['history', 'speed'])
  await assert.rejects(other.send('history', { match }), /unavailable/i)
  // Bypass logout notifications. A warm reader must authorize the session
  // again in its next snapshot before returning anything from the cache.
  await game.db.query('DELETE FROM sessions WHERE owner=$1', [peerSeat('Reader').owner])
  const [[code]] = await Promise.all([
    once(player.ws, 'close'),
    assert.rejects(player.send('history', { match }), /Test socket closed .* before reply/),
  ])
  assert.equal(code, 4001)
})
