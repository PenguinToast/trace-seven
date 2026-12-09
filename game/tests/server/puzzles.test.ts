import test from 'node:test'
import assert from 'node:assert/strict'
import { localServer, session } from './testServer.ts'
import { matchStore } from '../../server/matchStore.ts'
import { sweepReplays } from '../../server/replayRetention.ts'
import { playbackVersion } from '../../protocol.ts'
import { restorePlayback } from '../../engine/playback.ts'
import { matchStats } from '../../ui/table/matchStats.ts'

test('A player can revisit a solved puzzle, change the line and retain the solve across restarts', async (t) => {
  const { peer, restart, db } = await localServer(t)
  let player = await peer('a')
  const puzzle = 'pocket-change'
  await assert.rejects(player.send('solo', { puzzle: 'unknown' }), /Unknown puzzle/)
  const match = await player.send('solo', { puzzle, level: 0, side: 'runner', deck: {}, solved: true })
  const game = session(match)
  const opening = await game.watch(player)
  assert.equal(opening.brief.side, 'corp')
  assert.equal(opening.opponentDecklist, undefined)
  assert.equal(opening.brief.level, 2)
  assert.ok(!opening.brief.solved)
  assert.equal(opening.undo, false)
  const other = await peer('b')
  await assert.rejects(game.watch(other), /Table unavailable/)
  await assert.rejects(other.send('puzzleSolution', { match }), /Table unavailable/)
  for (const id of ['petty_cash', 'nanomanagement', 'project_ingatan']) {
    const state = await game.watch(player)
    const action = state.view.actions.find((a) => a.kind === 'play' && a.id === id &&
      (id !== 'petty_cash' || a.dynamic === 'discard-action'))
    assert.ok(action, id)
    await player.send('move', { ...game.stamp(state), key: action.key })
  }
  const midway = await game.watch(player)
  const tape = await player.send('puzzleSolution', { match, puzzle: 'seed-money', perspective: 'omni' })
  assert.equal(tape.perspective, 'corp')
  assert.deepEqual(tape.views[0], opening.view)
  assert.equal(tape.views.at(-1).winner, 'corp')
  const unchanged = await game.watch(player)
  assert.deepEqual(unchanged.view, midway.view)
  assert.equal(unchanged.brief.revision, midway.brief.revision)
  assert.equal(unchanged.brief.puzzleSolvedAt, undefined)
  assert.ok(!unchanged.brief.solved)
  for (let i = 0; i < 3; i++) await game.move(player, 'advance')
  await game.move(player, 'score')
  const solved = await game.watch(player)
  assert.equal(solved.brief.winner, 'corp')
  assert.equal(solved.brief.solved, true)
  assert.ok(solved.brief.puzzleSolvedAt)
  assert.ok(solved.undo)
  const recap = { match, perspective: 'corp', formatVersion: playbackVersion, stats: true }
  await assert.rejects(other.send('replay', recap), /Table unavailable/)
  const solvedStats = matchStats(restorePlayback(await player.send('replay', recap)))
  assert.equal(solvedStats?.corp.agendas, 1)
  assert.equal(solvedStats?.runner.basicCredit, 0)
  await player.send('rewind', { ...game.stamp(solved), to: 0 })
  await assert.rejects(player.send('replay', recap), /Complete the match/)
  await assert.rejects(player.send('move', { ...game.stamp(solved), key: 'undo' }), /board changed/)
  const reset = await game.watch(player)
  assert.deepEqual(reset.view, opening.view)
  assert.equal(reset.brief.winner, undefined)
  await game.move(player, 'credit')

  await restart()
  player = await peer('a')
  assert.equal(await player.send('solo', { puzzle }), match)
  const resumed = await game.watch(player)
  assert.equal(resumed.view.corp.credits, opening.view.corp.credits + 1)
  assert.equal(resumed.brief.solved, true)
  assert.equal(resumed.brief.puzzleSolvedAt, solved.brief.puzzleSolvedAt)
  assert.ok(player.lobby().games.some((g: typeof resumed.brief) => g.puzzle === puzzle && g.solved))

  await game.move(player, 'concede')
  // The solve stays on record. Stats follow the current attempt only.
  const lostStats = matchStats(restorePlayback(await player.send('replay', recap)))
  assert.equal(lostStats?.corp.agendas, 0)
  assert.equal(lostStats?.corp.basicCredit, 1)
  const end = (await game.watch(player)).brief.replayExpiresAt!
  const store = matchStore(db)
  await store.write(() => sweepReplays(db, '', end))
  assert.ok((await store.get('matches', match)).solved)
  const retry = await player.send('solo', { puzzle })
  assert.notEqual(retry, match)
  assert.deepEqual((await session(retry).watch(player)).view, opening.view)
  assert.equal(await player.send('solo', { puzzle }), retry)
})

test('Puzzle undo returns to the last player decision even across a bot rez or defeat', async (t) => {
  const { peer } = await localServer(t)
  const player = await peer('a')
  const game = session(await player.send('solo', { puzzle: 'seed-money' }))
  const opening = await game.watch(player)
  const run = opening.view.actions.find((a) => a.kind === 'run' && a.server === 'remote1')!
  await player.send('move', { ...game.stamp(opening), key: run.key })
  for (let i = 0; i < 80; i++) {
    const state = await game.watch(player)
    assert.equal(state.botError, undefined)
    if (state.view.decision === 'runner') break
    await new Promise((resolve) => setTimeout(resolve, 25))
  }
  assert.equal((await game.history(player)).at(-1)?.side, 'corp')
  await game.move(player, 'undo')
  assert.deepEqual((await game.watch(player)).view, opening.view)
  await game.move(player, 'concede')
  const lost = await game.watch(player)
  assert.ok(!lost.brief.solved)
  assert.equal(lost.brief.winner, 'corp')
  await game.move(player, 'undo')
  assert.deepEqual((await game.watch(player)).view, opening.view)
})
