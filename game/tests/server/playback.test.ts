import assert from 'node:assert/strict'
import test from 'node:test'
import { deflateSync, gzipSync, inflateSync } from 'node:zlib'
import { choose } from '../../ai.ts'
import { decks } from '../../catalog.ts'
import { packBoard, playbackTape, restorePlayback } from '../../engine/playback.ts'
import { compactTape } from '../../engine/recordedMessages.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { testDB } from './testServer.ts'

test('playback preserves each seat’s boards and logs without recovery inputs, menus or repeated snapshots', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'P', name: 'North', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'South', ready: true, deck: decks['starter-runner'] },
  }, 'Playback', { level: 1, seed: 'playback-size' })
  const memory = { corp: {}, runner: {} }
  for (let i = 0; !game.winner; i++) {
    const { frame } = await store.head(game)
    const actor = frame.corp.decision
    await store.move(game, actor, i === 48 ? 'concede' : choose(frame[actor], 'hard', memory[actor]))
  }
  const seats = ['corp', 'runner', 'omni'] as const
  const expected = new Map<string, string>()
  for (const seat of seats) {
    const legacy = await store.replay(game, 'corp', seat)
    const old = JSON.stringify(compactTape(legacy))
    const json = JSON.stringify(await store.playback(game, 'corp', seat))
    expected.set(seat, json)
    assert.ok(Buffer.byteLength(json) < Buffer.byteLength(old) / 2, seat + ' repeats too much board data')
    assert.ok(gzipSync(json).length < gzipSync(old).length, seat + ' gzip grew')
    const { steps } = JSON.parse(json)
    for (const { move, board } of steps) {
      assert.notEqual(move.kind, 'legacy')
      if (seat !== 'omni' && move.actor && move.actor !== seat) assert.deepEqual(move, { kind: 'private', actor: move.actor })
      for (const key of ['actions', 'nextActions', 'responses', 'prepare', 'promptMessage', 'window', 'stops', 'log'])
        assert.ok(!(key in board), key)
    }
    const decoded = restorePlayback(JSON.parse(json))
    assert.equal(decoded.views.length, legacy.views.length)
    for (const [i, view] of legacy.views.entries())
      assert.deepEqual(JSON.parse(JSON.stringify(packBoard(decoded.views[i]))), JSON.parse(JSON.stringify(packBoard(view))), seat + ' position ' + i)
    assert.deepEqual(JSON.parse(JSON.stringify(playbackTape(decoded))), JSON.parse(json))
  }

  // Simulate a retired client and recovery format. Any attempt to hydrate
  // these live menus or interpret the selected option would now fail.
  const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1', [game.id])
  for (const row of rows) {
    const saved = JSON.parse(inflateSync(row.frame).toString())
    delete saved.menu
    for (const seat of seats) {
      const board = saved.frame[seat]
      board.actions = null
      board.nextActions = 'retired'
      board.promptMessage = { key: 'other wording' }
      board.stops = { changed: true }
    }
    await db.query("UPDATE steps SET frame=$1, key=CASE WHEN rev=0 THEN key ELSE 'retired' END WHERE id=$2 AND rev=$3",
      [deflateSync(JSON.stringify(saved)), game.id, row.rev])
  }
  for (const seat of seats)
    assert.equal(JSON.stringify(await store.playback(game, 'corp', seat)), expected.get(seat))
})
