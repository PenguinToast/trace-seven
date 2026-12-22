import { assertFreshOffer } from './savedPosition.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { puzzlePause, puzzlePayment } from '../../puzzles/recording.ts'
import { puzzleChoice } from '../../puzzles/moves.ts'
import type { PuzzleListing } from '../../puzzles/listing.ts'
import { puzzleTurn, type PublishedPuzzle } from '../../puzzles/types.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { getPuzzle, importPuzzle } from '../../server/puzzleCatalog.ts'
import { getPuzzleStats } from '../../server/puzzleStats.ts'
import { localServer, session, verifiedSignup, type Peer } from './testServer.ts'
import { accountNodes } from './publicServer.ts'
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
  const counts = async () => (await getPuzzleStats(db, [puzzle]))[puzzle]
  assert.deepEqual(await counts(), { players: 0, solvers: 0, rewinds: 0, restarts: 0 })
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
  assertFreshOffer(tape.views[0], opening.view)
  assert.equal(tape.views.at(-1).winner, 'corp')
  const unchanged = await game.watch(player)
  assert.deepEqual(unchanged.view, midway.view)
  assert.equal(unchanged.brief.revision, midway.brief.revision)
  assert.equal(unchanged.brief.puzzleSolvedAt, undefined)
  assert.ok(!unchanged.brief.solved)
  assert.deepEqual(await counts(), { players: 1, solvers: 0, rewinds: 0, restarts: 0 })
  for (let i = 0; i < 3; i++) await game.move(player, 'advance')
  await game.move(player, 'score')
  const solved = await game.watch(player)
  assert.equal(solved.brief.winner, 'corp')
  assert.equal(solved.brief.solved, true)
  assert.ok(solved.brief.puzzleSolvedAt)
  assert.ok(solved.undo)
  const recap = { match, perspective: 'corp', formatVersion: playbackVersion, stats: true }
  await assert.rejects(other.send('replay', recap), /Table unavailable/)
  await assert.rejects(other.send('matchTotals', { match, branch: solved.brief.branch }), /Table unavailable/)
  const solvedStats = matchStats(restorePlayback(await player.send('replay', recap)))
  assert.equal(solvedStats?.corp.agendas, 1)
  assert.equal(solved.brief.totals?.corp.agendas, 1)
  assert.equal(solvedStats?.runner.basicCredit, 0)
  await player.send('rewind', { ...game.stamp(solved), to: 0 })
  assert.deepEqual(await counts(), { players: 1, solvers: 1, rewinds: 1, restarts: 0 })
  await assert.rejects(player.send('replay', recap), /Complete the match/)
  await assert.rejects(player.send('move', { ...game.stamp(solved), key: 'undo' }), /board changed/)
  const reset = await game.watch(player)
  assertFreshOffer(reset.view, opening.view)
  assert.equal(reset.brief.winner, undefined)
  assert.equal(reset.brief.totals, undefined)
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
  const result = (await game.watch(player)).brief
  assert.ok(result.totalsPending)
  const request = { match, branch: result.branch }
  await assert.rejects(player.send('matchTotals', { ...request, branch: solved.brief.branch }), /replay changed/)
  const totals = await player.send('matchTotals', request)
  assert.equal(totals.corp.basicCredit, 1)
  assert.deepEqual((await game.watch(player)).brief.totals, totals)
  const end = result.replayExpiresAt!
  const store = matchStore(db)
  await store.write(() => sweepReplays(db, '', end))
  assert.ok((await store.get('matches', match)).solved)
  const retained = (await store.get('matches', match)).scorecards!.corp
  assert.equal(retained.corp.agendas, 0)
  assert.equal(retained.corp.basicCredit, 1)
  const retry = await player.send('solo', { puzzle })
  assert.notEqual(retry, match)
  assertFreshOffer((await session(retry).watch(player)).view, opening.view)
  assert.equal(await player.send('solo', { puzzle }), retry)
  // The earlier solve and rewind survive expiry. A fresh attempt by
  // this player adds retries without counting a second player.
  const again = session(retry)
  await again.move(player, 'credit')
  const resetRequest = { ...again.stamp(await again.watch(player)), to: 0, restart: true }
  await player.send('rewind', resetRequest, 'restart-puzzle')
  await player.send('rewind', resetRequest, 'restart-puzzle')
  await again.move(player, 'credit')
  await again.move(player, 'undo')
  assert.deepEqual(await counts(), { players: 1, solvers: 1, rewinds: 2, restarts: 1 })
})

test('expiry after undo frees the puzzle slot and retains the earned solve', async t => {
  const { db, peer } = await localServer(t)
  const player = await peer('Solver'), puzzle = 'pocket-change'
  const id = await player.send('solo', { puzzle })
  const game = session(id)
  await solver(game, () => player).play((await getPuzzle(db, puzzle))!.moves)
  await game.move(player, 'undo')
  const store = matchStore(db)
  const m = await store.get('matches', id)
  assert.ok(m.solved && !m.winner && m.puzzleSolvedAt)
  const owner = m.seats.corp.owner === 'AI' ? m.seats.runner.owner : m.seats.corp.owner
  m.openExpiresAt = Date.now()
  await store.save(m)
  await store.write(() => sweepReplays(db))
  assert.equal((await db.query('SELECT id FROM steps WHERE id=$1', [id])).rowCount, 0)
  assert.equal(await store.puzzleAttempt(owner, puzzle), undefined)
  assert.deepEqual(await player.send('openMatches'), [])
  const kept = (await store.archive.lobbyGames(owner)).find(g => g.id === id)
  assert.ok(kept?.solved)
  assert.equal(kept.puzzleSolvedAt, m.puzzleSolvedAt)
  assert.notEqual(await player.send('solo', { puzzle }), id)
  assert.equal((await getPuzzleStats(db, [puzzle]))[puzzle].solvers, 1)
})

test('a finished puzzle starts a fresh attempt after rewind closes and keeps its solve and replay', async t => {
  const { db, peer } = await localServer(t)
  const player = await peer('Solver'), puzzle = 'pocket-change'
  const match = await player.send('solo', { puzzle })
  const game = session(match)
  const solved = await solver(game, () => player).play((await getPuzzle(db, puzzle))!.moves)
  const restart = { puzzle, restartPuzzle: match }
  assert.equal(await player.send('solo', restart), match)
  const store = matchStore(db)
  const result = await store.get('matches', match)
  result.lastActiveAt = Date.now() - 30 * 60_000
  await store.save(result)
  assert.equal((await game.watch(player)).undo, false)
  await assert.rejects(game.move(player, 'undo'), /30 minutes/)
  await assert.rejects(player.send('rewind', { ...game.stamp(solved), to: 0, restart: true }), /30 minutes/)
  assert.equal(await player.send('solo', { puzzle }), match)
  const retry = await player.send('solo', restart)
  assert.notEqual(retry, match)
  assert.equal(await player.send('solo', restart), retry)
  assert.equal(await player.send('solo', { puzzle }), retry)
  assert.ok(!(await session(retry).watch(player)).brief.winner)
  assert.ok((await game.watch(player)).brief.solved)
  assert.equal((await player.send('replay', { match, perspective: 'corp' })).views.at(-1).winner, 'corp')
  assert.equal((await getPuzzleStats(db, [puzzle]))[puzzle].solvers, 1)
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
  assertFreshOffer((await game.watch(player)).view, opening.view)
  await game.move(player, 'concede')
  const lost = await game.watch(player)
  assert.ok(!lost.brief.solved)
  assert.equal(lost.brief.winner, 'corp')
  await game.move(player, 'undo')
  assertFreshOffer((await game.watch(player)).view, opening.view)
})

test('Guest stats survive game deletion, replaying the puzzle and sign-up', async t => {
  const { db, left, a } = await accountNodes(t)
  const cookie = (await a('account')).guestCookie
  const guest = await left.browserGuest(cookie)
  const puzzle = 'fresh-coat'
  const counts = async () => (await getPuzzleStats(db, [puzzle]))[puzzle]
  const previous = await guest.send('solo', { puzzle })
  await session(previous).move(guest, 'credit')
  await session(previous).move(guest, 'undo')
  assert.deepEqual(await counts(), { players: 1, solvers: 0, rewinds: 1, restarts: 0 })
  const solution = (await getPuzzle(db, puzzle))!.moves
  await solver(session(previous), () => guest).play(solution)
  const solved = { players: 1, solvers: 1, rewinds: 1, restarts: 0 }
  const store = matchStore(db)
  const expired = await store.get('matches', previous)
  expired.guestExpiresAt = Date.now()
  await store.save(expired)
  await store.write(() => sweepReplays(db))
  assert.equal((await db.query('SELECT id FROM matches WHERE id=$1', [previous])).rowCount, 0)
  assert.deepEqual(await counts(), solved)
  const live = session(await guest.send('solo', { puzzle }))
  await solver(live, () => guest).play(solution)
  assert.deepEqual(await counts(), solved)
  const signup = { ...await verifiedSignup(db, 'NewSolver'), password: 'Nights in New Angeles' }
  assert.equal((await a('register', signup, cookie)).status, 200)
  assert.deepEqual(await counts(), solved)
})

function solver(game: ReturnType<typeof session>, player: () => Peer) {
  async function ready() {
    for (let i = 0; i < 200; i++) {
      const snap = await game.watch(player())
      assert.equal(snap.botError, undefined)
      assert.ok(!('puzzlePlan' in snap.brief))
      if (snap.view.actions.length || snap.view.winner) return snap
      await new Promise(resolve => setTimeout(resolve, 25))
    }
    throw Error('Architect did not finish its turn')
  }
  async function play(moves: PublishedPuzzle['moves']) {
    for (const step of moves) {
      const snap = await ready()
      const { action } = puzzleChoice(snap.view, step, 'Solver')
      await player().send('move', { ...game.stamp(snap), key: action.key })
    }
    return ready()
  }
  return { ready, play }
}

test('Either opponent can open a puzzle before the first solver turn, including after restore and restart', async t => {
  const { db, peer, restart } = await localServer(t)
  let player = await peer('a')
  for (const side of ['runner', 'corp'] as const) {
    const active = side === 'runner' ? 'corp' : 'runner'
    const puzzle = sample(side, s => s)
    puzzle.active = active
    puzzle.clicks = 1
    puzzle.servers![1].ice = side === 'corp' ? [{ id: 'maskirovka', rezzed: false }] : []
    puzzle.rig = []
    puzzle.intel = [{ side, resource: 'clicks' }, { side: active, resource: 'clicks' }]
    const mode = 'record'
    const { offer } = puzzleAuthorPlay({ mode, puzzle, capture: true })
    assert.ok(offer)
    assert.equal(offer.step.at.turn, 0)
    assert.equal(offer.step.at.active, active)
    const opening = offer.options.find(({ move }) => active === 'corp' ? move.kind === 'credit'
      : move.kind === 'run' && move.server === 'remote1')!
    puzzle.decisions = [{ at: offer.step.at, move: opening.move }]
    let b = puzzleAuthorPlay({ mode, puzzle })
    const sequence = side === 'corp' ? ['rez', 'continue', 'advance', 'score'] : ['run', 'continue', 'choice']
    for (const kind of sequence) {
      assert.equal(puzzleTurn(b.view, side), kind === 'rez' ? 0 : 1)
      const a = b.view.actions.find(a => a.kind === kind && (kind !== 'run' || a.server === 'remote1'))!
      b = puzzleAuthorPlay({ mode, puzzle, action: { key: a.key } })
      puzzle.moves = b.moves
    }
    assert.equal(b.verified, true)
    await importPuzzle(db, puzzle)
    const match = await player.send('solo', { puzzle: puzzle.id })
    const game = session(match)
    const { ready, play } = solver(game, () => player)
    const first = await ready()
    const demo = await player.send('puzzleSolution', { match })
    assert.equal(demo.views[0].active, active)
    assert.equal(demo.views[0].side, side)
    assert.equal(demo.views[0][active].clicks, 1)
    assert.equal(demo.views[0][side].clicks, 0)
    if (active === 'corp') assert.equal(first.view.corp.credits, puzzle.corp.credits + 1)
    else assert.equal(first.view.run?.server, 'remote1')
    assert.ok(first.step)
    assert.equal(first.opponentPaceOpening, true)
    assert.equal(first.undo, false)
    await restart()
    player = await peer('a')
    const restored = await ready()
    assert.deepEqual(restored.view, first.view)
    assert.equal(restored.undo, false)
    const response = await play(puzzle.moves.slice(0, 1))
    assert.equal(response.opponentPaceOpening, undefined)
    assert.equal(response.undo, true)
    await player.send('move', { ...game.stamp(response), key: 'undo' })
    assert.equal((await ready()).undo, false)
    const solved = await play(puzzle.moves)
    assert.equal(solved.view.winner, side)
    await player.send('rewind', { ...game.stamp(solved), to: 0 })
    const restarted = await ready()
    assertFreshOffer(restarted.view, first.view)
    assert.equal(restarted.undo, false)
  }
})

test('Opponent timing and whole payments survive authoring, bot play, restore and restart on different splits', async t => {
  const { db, peer, restart } = await localServer(t)
  const puzzle = sample('corp', s => s)
  puzzle.active = 'runner'
  puzzle.clicks = 1
  puzzle.rig = ['paladin_poemu', 'urban_art_vernissage'].map(id => ({ id, counters: { credit: 2 } }))
  puzzle.runner.hand = ['buzzsaw']
  puzzle.timing = { corp: { stops: { payment: 'always' } }, runner: { stops: { initiation: 'always' } } }
  const mode = 'record'
  const capture = () => puzzleAuthorPlay({ mode, puzzle, capture: true })
  let b = capture()
  assert.equal(b.view.stops?.initiation, 'always')
  puzzle.decisions = [{ at: b.offer!.step.at, move: puzzlePause(b.view, 'stop/payment/always')! }]
  b = capture()
  assert.equal(b.view.stops?.payment, 'always')
  const install = b.offer!.options.find(o => o.move.kind === 'install')!
  puzzle.decisions.push({ at: b.offer!.step.at, move: install.move })
  b = capture()
  const payment = b.view
  const at = b.offer!.step.at
  const [paladin, art] = payment.funding!.sources
  const key = payment.actions.find(a => a.mode === 0)!.key
  // These plans have the same menu key. Only the later contributions differ.
  const split = (n: number) => puzzlePayment(payment, key, [
    { source: paladin.uid!, amount: 0 }, { source: art.uid!, amount: n }, { source: 'pool', amount: 4 - n },
  ])!.move
  puzzle.decisions.push({ at, move: split(1) })
  const { offer } = puzzleAuthorPlay({ mode, puzzle, stop: 2 })
  assert.deepEqual(offer!.options.find(o => o.key === offer!.selected)?.move, split(1))
  b = capture()
  assert.equal(b.view.side, 'corp')
  for (const kind of ['continue', 'advance', 'score']) {
    const key = b.view.actions.find(a => a.kind === kind)!.key
    b = puzzleAuthorPlay({ mode, puzzle, action: { key } })
    puzzle.moves = b.moves
  }
  assert(b.verified)
  puzzle.alternatives = [{ moves: puzzle.moves, decisions: [...puzzle.decisions.slice(0, -1), { at, move: split(0) }] }]
  await importPuzzle(db, JSON.parse(JSON.stringify(puzzle)))

  let player = await peer('a')
  const match = await player.send('solo', { puzzle: puzzle.id })
  const game = session(match)
  const { ready, play } = solver(game, () => player)
  const first = await ready()
  assert.equal(first.view.stops?.payment, 'always')
  const balance = first.view.runner.credits
  assert.ok(balance === 1 || balance === 2)
  await restart()
  player = await peer('a')
  assert.deepEqual((await ready()).view, first.view)
  const solved = await play(puzzle.moves)
  assert.equal(solved.view.winner, 'corp')
  await player.send('rewind', { ...game.stamp(solved), to: 0, restart: true })
  assert.equal((await ready()).view.runner.credits, 3 - balance)
  assert.equal((await play(puzzle.moves)).view.winner, 'corp')
})

test('A three-turn goal keeps its count and deadline across opponent turns, recovery and rewind', async t => {
  const { db, peer, restart } = await localServer(t)
  let player = await peer('a')
  const p = (await getPuzzle(db, 'demolition-contract'))!
  const game = session(await player.send('solo', { puzzle: p.id }))
  const { ready, play } = solver(game, () => player)
  const last = p.moves.map(m => m.kind).lastIndexOf('end-turn') + 1
  const finalTurn = await play(p.moves.slice(0, last))
  assert.equal(finalTurn.view.puzzleCount, 2)
  await restart()
  player = await peer('a')
  assert.deepEqual((await ready()).view, finalTurn.view)
  const credit = { kind: 'credit', actor: 'runner' } as const
  const missed = await play([credit, credit, credit, credit, { kind: 'end-turn', actor: 'runner' }])
  assert.equal(missed.view.winCondition, 'turnEnded')
  assert.ok(!missed.brief.solved)
  await player.send('rewind', { ...game.stamp(missed), to: finalTurn.step })
  const solved = await play(p.moves.slice(last))
  assert.equal(solved.view.puzzleCount, 4)
  assert.ok(solved.brief.solved)
})

test('Architect can react to a hidden card, preserve the reply on recovery and rotate ties on Restart', async t => {
  const { db, peer, restart } = await localServer(t)
  let player = await peer('a')
  const p = (await getPuzzle(db, 'branch-office'))!
  const alternate = p.alternatives![0]
  const imported: PublishedPuzzle = {
    ...p, id: 'other-office', intel: [], preferWhen: { zone: 'stack', card: 'fermenter', atLeast: 1 },
  }
  const extra = { ...alternate, replies: alternate.replies!.map(r => ({
    ...r, comment: 'private', move: { ...r.move, caption: 'private' },
  })) }
  await importPuzzle(db, { ...imported, alternatives: [extra],
    preferWhen: { ...imported.preferWhen, notes: 'private' } })
  assert.deepEqual(await getPuzzle(db, imported.id), imported)
  const listing: PuzzleListing = (await player.send('puzzles')).find((v: PuzzleListing) => v.id === imported.id)
  assert.equal(listing.plans, 2)
  for (const key of ['moves', 'replies', 'preferWhen', 'alternatives']) assert.ok(!(key in listing))
  const match = await player.send('solo', { puzzle: imported.id })
  const game = session(match)
  const { ready, play } = solver(game, () => player)
  const opening = p.moves.slice(0, p.moves.findIndex(m => m.kind === 'end-turn') + 1)
  assert.deepEqual(alternate.moves.slice(0, opening.length), opening)
  const first = await play(opening)
  await restart()
  player = await peer('a')
  assert.deepEqual((await ready()).view, first.view)
  await player.send('rewind', { ...game.stamp(first), to: 0 })
  const challenges = []
  for (let i = 0; i < 2; i++) {
    let position = await play(opening)
    if (!i) assertFreshOffer(position.view, first.view)
    const lockdown = position.view.corp.other[0].id
    challenges.push(lockdown)
    if (lockdown === 'next_activation_command') {
      await player.send('rewind', { ...game.stamp(position), to: 0 })
      // The rig stays the same in both openings. Only taking a credit
      // leaves Fermenter in the stack when the Corp chooses a plan.
      const drawn = await play([{ kind: 'draw', actor: 'runner' }, { kind: 'end-turn', actor: 'runner' }])
      assert.equal(drawn.view.runner.hand[0].id, 'fermenter')
      assert.equal(drawn.view.corp.other[0].id, lockdown)
      await player.send('rewind', { ...game.stamp(drawn), to: 0 })
      const weak = await play([{ kind: 'credit', actor: 'runner' }, { kind: 'end-turn', actor: 'runner' }])
      assert.equal(weak.view.corp.other[0].id, 'napd_cordon')
      assert.equal(weak.view.runner.deckOrder, undefined)
      assert.equal(weak.view.corp.deckOrder, undefined)
      assert.ok(weak.view.corp.hand.length && weak.view.corp.hand.every(c => !c.id))
      await restart()
      player = await peer('a')
      assert.deepEqual((await ready()).view, weak.view)
      const counter = await player.send('puzzleSolution', { match, perspective: 'omni' })
      assert.equal(counter.perspective, 'runner')
      assert.ok(counter.views.every((v: typeof weak.view) =>
        !v.runner.deckOrder && !v.corp.deckOrder && v.corp.hand.every(c => !c.id)))
      assert.ok(counter.views.some((v: typeof weak.view) => v.corp.other[0]?.id === 'napd_cordon'))
      await player.send('rewind', { ...game.stamp(weak), to: 0 })
      position = await play(opening)
      assert.equal(position.view.corp.other[0].id, lockdown)
    }
    const demo = await player.send('puzzleSolution', { match })
    assert.ok(demo.views.some((v: typeof position.view) => v.corp.other[0]?.id === lockdown))
    const line = lockdown === 'napd_cordon' ? p : alternate
    const won = await play(line.moves.slice(opening.length))
    assert.equal(won.brief.winner, 'runner')
    if (!i) {
      await player.send('rewind', { ...game.stamp(won), to: 0, restart: true })
      assert.ok((await ready()).brief.solved)
    }
  }
  assert.deepEqual(challenges.sort(), ['napd_cordon', 'next_activation_command'])
})

test('An imported position is playable without a build, retains its ID, and round-trips with its demonstration', async t => {
  const { db, peer, restart } = await localServer(t)
  let player = await peer('a')
  const base = (await getPuzzle(db, 'pocket-change'))!
  const p: PublishedPuzzle = {
    ...base, id: 'alternate-line', title: 'Alternate line',
    intel: [{ zone: 'rd', start: 2, count: 1 }, { zone: 'grip', show: 'count' }, 'One card is known.'],
  }
  // Editor metadata can appear on the position or on individual facts.
  // Ignore it for publication, reimport and the public catalog.
  const newer = {
    ...p, draft: { notes: ['private'] },
    corp: { ...p.corp, label: 'Seat 1' }, target: { ...p.target, label: 'Finish' },
    intel: p.intel!.map(f => typeof f === 'string' ? f : { ...f, label: 'Clue' }),
    moves: p.moves.map(m => m.kind === 'play' ? { ...m, note: 'Draft', card: { ...m.card, art: 1 } } : m),
  }
  const ignored = new Set<string>()
  assert.equal(await importPuzzle(db, newer, ignored), true)
  assert.ok(ignored.has('moves[0].note') && ignored.has('moves[0].card.art'))
  assert.equal(newer.corp.label, 'Seat 1')
  assert.deepEqual(await getPuzzle(db, p.id), p)
  assert.equal(await importPuzzle(db, p), false)
  assert.equal(await importPuzzle(db, { ...newer, draft: null }), false)
  // An older database and a current export still name the same solution.
  await db.query("UPDATE puzzle_catalog SET definition=definition-'solutionVersion' WHERE id=$1", [p.id])
  const { solutionVersion: _, ...original } = p
  assert.deepEqual(await getPuzzle(db, p.id), p)
  assert.equal(await importPuzzle(db, original), false)
  assert.equal(await importPuzzle(db, p), false)
  const listing: PuzzleListing[] = await player.send('puzzles')
  const visible = listing.find(v => v.id === p.id)!
  assert.deepEqual(visible.target, p.target)
  for (const key of ['moves', 'corp', 'runner', 'servers', 'rig', 'flags', 'draft']) assert.ok(!(key in visible))
  assert.ok(visible.cards.includes('whitespace'))
  assert.deepEqual(visible.cards, [...new Set(visible.cards)].sort())
  assert.match(JSON.stringify(visible.intel), /whitespace/)
  assert.doesNotMatch(JSON.stringify(visible.intel), /palisade|tithe|carmen/)
  const match = await player.send('solo', { puzzle: p.id })
  const game = session(match)
  await game.move(player, 'credit')
  const after = await game.watch(player)
  const next = { ...p, id: 'another-puzzle' }
  await assert.rejects(importPuzzle(db, { ...p, clicks: p.clicks + 1 }), /different puzzle/)
  await assert.rejects(importPuzzle(db, { ...next, moves: p.moves.slice(0, -1) }), /Incomplete solution/)
  await assert.rejects(importPuzzle(db, { ...next, rig: ['project_ingatan'] }), /rig card/)
  await assert.rejects(importPuzzle(db, { ...newer, target: { kind: 'unknown' } }), /target kind/)
  for (const move of [{ kind: 'credit', actor: 'runner' }, { kind: 'private', actor: 'corp' },
    { kind: 'invented', actor: 'corp' }, 'Gain 1 credit']) {
    await assert.rejects(importPuzzle(db, { ...next, moves: [move] }), /Invalid moves\[0\]/)
  }
  for (const selector of [
    { zone: 'hq', side: 'runner', resource: 'credits' },
    { zone: 'rd', start: 3, count: 2 }, { zone: 'root', server: 'remote1' },
    { zone: 'hq', counter: 'power' }, { zone: 'rd', show: 'card' }, { side: 'runner', resource: 'mark' },
  ]) await assert.rejects(importPuzzle(db, { ...next, intel: [selector] }), /intel/)
  await assert.rejects(importPuzzle(db, [next]), /single puzzle object/)
  assert.equal(await getPuzzle(db, next.id), undefined)
  await restart()
  player = await peer('a')
  assert.equal(await player.send('solo', { puzzle: p.id }), match)
  assert.deepEqual((await game.watch(player)).view, after.view)
  const demonstration = await player.send('puzzleSolution', { match })
  assert.equal(demonstration.views.at(-1).winner, p.side)
  await game.move(player, 'undo')
  assertFreshOffer((await game.watch(player)).view, demonstration.views[0])
})
