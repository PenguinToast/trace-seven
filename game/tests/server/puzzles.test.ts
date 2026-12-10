import test from 'node:test'
import assert from 'node:assert/strict'
import { decisionLabel } from '../../decisionLabels.ts'
import { puzzleFormatVersion, type PublishedPuzzle, type Puzzle } from '../../puzzles/types.ts'
import { getPuzzle, importPuzzles, listPuzzles } from '../../server/puzzleCatalog.ts'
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

test('A three-turn goal keeps its count and deadline across opponent turns, recovery and rewind', async t => {
  const { db, peer, restart } = await localServer(t)
  let player = await peer('a')
  const p = (await getPuzzle(db, 'demolition-contract'))!
  const game = session(await player.send('solo', { puzzle: p.id }))
  async function ready() {
    for (let i = 0; i < 200; i++) {
      const snap = await game.watch(player)
      assert.equal(snap.botError, undefined)
      if (snap.view.actions.length || snap.view.winner) return snap
      await new Promise(resolve => setTimeout(resolve, 25))
    }
    throw Error('Architect did not finish its turn')
  }
  async function play(moves: typeof p.moves) {
    for (const step of moves) {
      const snap = await ready()
      const [label, copy] = typeof step === 'string' ? [step, 1] as const : step
      const action = snap.view.actions.filter(a => decisionLabel(snap.view, a) === label)[copy - 1]
      assert.ok(action, label)
      await player.send('move', { ...game.stamp(snap), key: action.key })
    }
    return ready()
  }
  const last = p.moves.lastIndexOf('End turn') + 1
  const finalTurn = await play(p.moves.slice(0, last))
  assert.equal(finalTurn.view.puzzleCount, 2)
  await restart()
  player = await peer('a')
  assert.deepEqual((await ready()).view, finalTurn.view)
  const missed = await play([...Array<string>(4).fill('Gain 1 credit'), 'End turn'])
  assert.equal(missed.view.winCondition, 'turnEnded')
  assert.ok(!missed.brief.solved)
  await player.send('rewind', { ...game.stamp(missed), to: finalTurn.step })
  const solved = await play(p.moves.slice(last))
  assert.equal(solved.view.puzzleCount, 4)
  assert.ok(solved.brief.solved)
})

test('An imported position is playable without a build, retains its ID, and round-trips with its demonstration', async t => {
  const { db, peer, restart } = await localServer(t)
  let player = await peer('a')
  const base = (await getPuzzle(db, 'pocket-change'))!
  const { goal, intel, ...setup } = base
  const p: PublishedPuzzle = {
    ...setup, id: 'alternate-line', title: 'Alternate line',
    intel: [{ zone: 'rd', start: 2, count: 1 }, { zone: 'grip', show: 'count' }, 'One card is known.'],
  }
  const old = { ...setup, id: 'legacy-line', goal: 'Score Project Ingatan.', intel: 'You have three clicks.' }
  const oldFile = { ...old, solution: ['A retired written step.'] }
  assert.equal(await importPuzzles(db, [p, oldFile]), 2)
  const stored = async (id: string) => (await db.query('SELECT definition FROM puzzle_catalog WHERE id=$1', [id])).rows[0].definition
  assert.deepEqual(await stored(old.id), old)
  // Simulate records published before written steps were retired. A release
  // can refresh its own entries, but must never rewrite an imported original.
  for (const prior of [oldFile, { ...base, solution: oldFile.solution }])
    await db.query('UPDATE puzzle_catalog SET definition=$2 WHERE id=$1', [prior.id, JSON.stringify(prior)])
  assert.deepEqual(await getPuzzle(db, old.id), old)
  assert.equal(await importPuzzles(db, [p, oldFile]), 0)
  assert.equal(await importPuzzles(db, [old]), 0)
  assert.deepEqual((await listPuzzles(db)).find(v => v.id === p.id), p)
  const { moves, ...visible } = p
  const listing: Puzzle[] = await player.send('puzzles', { formatVersion: puzzleFormatVersion })
  assert.deepEqual(listing.find(v => v.id === p.id), visible)
  const previous: Puzzle[] = await player.send('puzzles', { formatVersion: 2 })
  assert.deepEqual(previous.find(v => v.id === p.id), { ...visible, solution: [p.insight] })
  const legacy: (Puzzle & { solution: string[] })[] = await player.send('puzzles')
  const fallback = legacy.find(v => v.id === p.id)!
  assert.deepEqual(fallback.solution, [p.insight])
  assert.match(fallback.goal!, /Project Ingatan/)
  assert.equal(typeof fallback.intel, 'string')
  assert.match(fallback.intel as string, /Whitespace/)
  assert.doesNotMatch(fallback.intel as string, /Palisade|Tithe|Carmen/)
  const { moves: oldMoves, ...oldVisible } = old
  assert.deepEqual(listing.find(v => v.id === old.id), oldVisible)
  assert.deepEqual(legacy.find(v => v.id === old.id), { ...oldVisible, solution: [old.insight] })
  const match = await player.send('solo', { puzzle: p.id })
  const game = session(match)
  await game.move(player, 'credit')
  const after = await game.watch(player)
  const next = { ...p, id: 'another-puzzle' }
  await assert.rejects(importPuzzles(db, [next, { ...p, clicks: p.clicks + 1 }]), /different puzzle/)
  await assert.rejects(importPuzzles(db, [next, { ...p, moves: moves.slice(0, -1) }]), /Incomplete solution/)
  await assert.rejects(importPuzzles(db, [{ ...next, rig: ['project_ingatan'] }]), /rig card/)
  for (const selector of [
    { zone: 'rd', start: 3, count: 2 }, { zone: 'root', server: 'remote1' },
    { zone: 'hq', counter: 'power' }, { zone: 'rd', show: 'card' }, { side: 'runner', resource: 'mark' },
  ]) await assert.rejects(importPuzzles(db, [{ ...next, intel: [selector] }]), /intel/)
  assert.equal(await getPuzzle(db, next.id), undefined)
  await restart()
  assert.deepEqual(await stored(old.id), oldFile)
  assert.deepEqual(await stored(base.id), base)
  player = await peer('a')
  assert.equal(await player.send('solo', { puzzle: p.id }), match)
  assert.deepEqual((await game.watch(player)).view, after.view)
  const demonstration = await player.send('puzzleSolution', { match })
  assert.equal(demonstration.views.at(-1).winner, p.side)
  await game.move(player, 'undo')
  assert.deepEqual((await game.watch(player)).view, demonstration.views[0])
})
