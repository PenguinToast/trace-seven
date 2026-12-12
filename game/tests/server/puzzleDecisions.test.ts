import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { recordReply, withLines } from '../../puzzles/author.ts'
import { puzzles } from '../../puzzles/index.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import type { PuzzleDecision, PuzzleMove } from '../../puzzles/types.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { puzzleChoice, puzzleMoment, puzzlePlan, puzzleReply } from '../../server/puzzleMoves.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'
import { checkAuthoredSolution, validateDraft } from '../../server/puzzleValidation.ts'
import { localServer, session } from './testServer.ts'

const run: PuzzleMove = { kind: 'run', actor: 'runner', server: 'remote1' }
const leave: PuzzleMove = { kind: 'pass', actor: 'corp' }
const rez: PuzzleMove = { kind: 'rez', actor: 'corp', card: { id: 'maskirovka' }, credits: 3 }
const jack: PuzzleMove = { kind: 'jack-out', actor: 'runner' }
const credit: PuzzleMove = { kind: 'credit', actor: 'runner' }
const finish: PuzzleMove[] = [
  { kind: 'approach', actor: 'runner', server: 'remote1' },
  { kind: 'steal', actor: 'runner', card: { id: 'offworld_office' }, credits: 0 },
]
const breakIce: PuzzleMove = {
  actor: 'runner', breaker: { id: 'cleaver' }, clicks: 0, credits: 1,
  ice: { id: 'maskirovka' }, kind: 'break', subroutines: [0, 1],
}

function firstApproach() {
  const p = sample('runner', s => s)
  p.clicks = 3
  p.servers![1].ice = [{ id: 'maskirovka', rezzed: false }]
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p)
  const play = (m: PuzzleMove) => game.apply(game.actingSeat, puzzleChoice(game.project(game.actingSeat), m, p.id).action.key)
  play(run)
  const view = game.project('corp')
  const at = puzzleMoment(view, {})
  return { p, game, play, at, view }
}

test('A Runner author can capture a Corp reply, branch from it and change the opening without losing the first win', () => {
  const { p } = firstApproach()
  const mode = 'record'
  const start = puzzleAuthorPlay({ mode, puzzle: p })
  const key = puzzleChoice(start.view, run, p.id).action.key
  const paused = puzzleAuthorPlay({ mode, puzzle: p, action: { key }, capture: true })
  assert.equal(paused.view.side, 'corp')
  assert.deepEqual(paused.moves, [run])
  const { step, options } = paused.offer!
  const selected = options.find(o => o.move.kind === 'pass')!
  let puzzle: typeof p = { ...p, moves: paused.moves }
  puzzle = withLines(puzzle, recordReply(puzzle, 0, paused, { at: step.at, move: selected.move }, false).lines)
  puzzle.moves.push(...finish)
  const win = puzzleAuthorPlay({ mode, puzzle })
  assert.equal(win.verified, true)
  assert.equal(win.view.side, 'runner')
  assert.equal(win.view.corp.deckOrder, undefined)
  const seek = puzzleAuthorPlay({ mode, puzzle, moves: [run], stop: 0 })
  assert.equal(seek.offer?.step.rule, 0)
  const branch = recordReply(puzzle, 0, seek, {
    at: step.at, move: rez, when: { side: 'runner', resource: 'credits', atLeast: 6 },
  }, true)
  assert.deepEqual(branch.lines[0].moves, win.moves)
  assert.deepEqual(branch.lines[1].moves, [run])
  puzzle = withLines(puzzle, branch.lines)
  const line = branch.index
  puzzle.alternatives![0].moves.push(breakIce, ...finish)
  const blocked = puzzleAuthorPlay({ mode, puzzle, line })
  assert.equal(blocked.view.winner, 'runner')
  assert(blocked.steps?.[0].mismatch)
  assert.equal(blocked.verified, false)
  puzzle.alternatives![0].moves.unshift(credit)
  assert(puzzleAuthorPlay({ mode, puzzle, line }).verified)
  assert(puzzleAuthorPlay({ mode, puzzle, line: 0 }).verified)
})

test('A shared puzzle rechecks a rez on rewind and shows the winning line for that reply', async t => {
  const { p, at } = firstApproach()
  p.moves = [run, breakIce, ...finish]
  p.decisions = [{ at, move: rez }]
  p.alternatives = [{
    moves: [credit, run, ...finish],
    decisions: [{ at, move: leave, when: { all: [
      { zone: 'rig', card: 'cleaver', atLeast: 1 },
      { side: 'runner', resource: 'credits', atLeast: 6 },
    ] } }],
  }]
  // The original win can also be entirely Architect-driven. In that case
  // its five-credit opening still has to work with the new rule in place.
  checkAuthoredSolution(validateDraft({ ...p, decisions: [] }), p.id)
  const { peer } = await localServer(t)
  const owner = await peer('author')
  const player = await peer('solver')
  const { id: draft, revision } = await owner.send('savePuzzleDraft', { puzzle: p })
  const { publication } = await owner.send('publishPuzzle', { draft, revision, visibility: 'link' })
  const match = await player.send('solo', { puzzle: publication.id, puzzleKey: publication.key })
  const game = session(match)
  async function ready() {
    for (let i = 0; i < 200; i++) {
      const snap = await game.watch(player)
      assert.equal(snap.botError, undefined)
      if (snap.view.actions.length || snap.view.winner) return snap
      await new Promise(resolve => setTimeout(resolve, 25))
    }
    throw Error('Waiting for Corp reply')
  }
  for (const [i, line] of [p, ...p.alternatives].entries()) {
    for (const move of line.moves) {
      const snap = await ready()
      const { action } = puzzleChoice(snap.view, move, 'Solver')
      await player.send('move', { ...game.stamp(snap), key: action.key })
    }
    const solved = await ready()
    assert.equal(solved.view.winner, 'runner')
    const tape = await player.send('puzzleSolution', { match })
    assert.deepEqual(tape.decisions, puzzleSolution(p, i, publication.id).decisions)
    if (!i) await player.send('rewind', { ...game.stamp(solved), to: 0 })
  }
})

test('A common reply keeps both continuations until a later approach distinguishes them', () => {
  const { p, at } = firstApproach()
  const first: PuzzleDecision = { at, move: leave }
  const next = { ...at, occurrence: 2 }
  p.decisions = [first, { at: next, move: rez, when: { side: 'runner', resource: 'credits', atLeast: 6 } }]
  p.moves = [run, jack, credit, run, breakIce, ...finish]
  p.alternatives = [{
    decisions: [{ ...first, when: { zone: 'hq', card: 'hedge_fund', equals: 1 } }, { at: next, move: leave }],
    moves: [run, jack, run, ...finish],
  }]
  const edition = 'user-' + crypto.randomUUID()
  checkAuthoredSolution(validateDraft(p), edition)
  const replay = puzzleSolution(p, 1, edition)
  assert(replay.views.every(v => !v.puzzleApproach && !v.servers.find(s => s.id === 'remote1')?.ice[0]?.id))
  assert(replay.moves?.every(m => !('actor' in m) || m.actor !== 'corp' || m.kind === 'private'))

  // Giving both openings six credits forces the rez, even with the pass
  // branch first in the tie order. Only its own demonstration becomes stale.
  p.alternatives[0].moves.splice(2, 0, credit)
  checkAuthoredSolution(p, edition, 0)
  assert.throws(() => checkAuthoredSolution(p, edition), /Unreachable/)
})

test('A repeat follows the same ice once per approach, with an explicit later reply taking precedence', () => {
  const { p, view, game, play, at } = firstApproach()
  p.decisions = [{ at, move: leave, repeat: true }, { at: { ...at, occurrence: 3 }, move: rez }]
  p.moves = [run, jack, run, jack, run, breakIce, ...finish]
  checkAuthoredSolution(validateDraft(p), p.id)
  const plan = puzzlePlan(p, 0), memory: Memory = {}
  const reply = (v = view) => puzzleReply(v, plan, memory, () => game.project('omni'))
  assert.equal(reply(), puzzleChoice(view, leave, p.id).action.key)
  assert.equal(reply(), undefined) // Another offer during the same window.
  play(leave)
  play(jack)
  play(run)
  const second = game.project('corp')
  assert.equal(puzzleMoment(second, memory).occurrence, 2)
  second.run!.position++
  assert.equal(reply(second), puzzleChoice(second, leave, p.id).action.key)
  second.run!.ice = 'another-copy'
  assert.equal(reply(second), undefined)

  // An author can revisit the original decision even if it is blocked.
  // Later approaches must respect the condition just as live play does.
  p.decisions = [{ at, move: leave, repeat: true, when: { side: 'runner', resource: 'credits', atMost: 5 } }]
  p.moves = [run, jack, credit, run]
  const secondOffer = puzzleAuthorPlay({ mode: 'record', puzzle: p, capture: true })
  assert.equal(secondOffer.offer?.step.at.occurrence, 2)
  assert.equal(secondOffer.offer?.step.rule, undefined)
})

test('Strict conditions and illegal moves fall through. An explicit Architect decision consumes its place', () => {
  const { p, at, view, game } = firstApproach()
  p.decisions = [{ at, move: rez, when: { side: 'runner', resource: 'credits', equals: 0 } }]
  p.alternatives = [{ moves: [], decisions: [{ at, move: { ...rez, credits: 2 } }] }]
  const reply = (memory: Memory) => puzzleReply(view, puzzlePlan(p, 0), memory, () => game.project('omni'))
  const none: Memory = {}
  assert.equal(reply(none), undefined)
  assert.equal(none.puzzle?.used, undefined)
  const delegated: Memory = {}
  p.alternatives.push({ moves: [], decisions: [{ at }] })
  assert.equal(reply(delegated), undefined)
  assert.equal(delegated.puzzle?.line, 2)
  assert.equal(delegated.puzzle?.used, 0)
  assert.equal(delegated.puzzle?.next, 1)
  assert.throws(() => validateDraft({ ...p, decisions: [{ at, key: '23.1' }] }))
})

test('Inserting an earlier branch preserves the paths where Architect already handled that moment', () => {
  const { p, at, view, game, play } = firstApproach()
  const later = { ...at, occurrence: 2 }
  p.decisions = [{ at }, { at: later, move: leave }]
  p.alternatives = [
    { moves: [], decisions: [{ at: later, move: rez }] },
    { moves: [], decisions: [{ at, move: rez }] },
  ]
  const memory: Memory = {}
  const plan = puzzlePlan(p, 1)
  const reply = (v = view) => puzzleReply(v, plan, memory, () => game.project('omni'))
  assert.equal(reply(), undefined)
  assert.deepEqual(memory.puzzle?.candidates, [{ line: 1, next: 0 }, { line: 0, next: 1 }])
  play(leave)
  play(jack)
  play(run)
  const second = game.project('corp')
  assert.equal(reply(second), puzzleChoice(second, rez, p.id).action.key)
  assert.equal(memory.puzzle?.line, 1)
})

test('Runner action plans can be recorded and checked, including all alternatives of a legacy import', () => {
  const p = structuredClone(puzzles.find(p => p.id === 'match-point')!)
  checkAuthoredSolution(validateDraft(p), p.id)
  for (const line of [p, ...p.alternatives!]) {
    const opening = line.moves.slice(0, line.moves.findIndex(m => m.kind === 'end-turn') + 1)
    let puzzle = withLines(p, [{ moves: opening }])
    for (const { move, clicks } of line.replies!) {
      const paused = puzzleAuthorPlay({ mode: 'record', puzzle, capture: true })
      assert.equal(paused.view.side, 'runner')
      const { at } = paused.offer!.step
      assert.equal(at.clicks, clicks)
      const key = puzzleChoice(paused.view, move, p.id).action.key
      const selected = paused.offer!.options.find(o => o.key === key)!
      const { lines } = recordReply(puzzle, 0, paused, { at, move: selected.move }, false)
      puzzle = withLines(puzzle, lines)
    }
    line.decisions = puzzle.decisions
    delete line.replies
    delete line.preferWhen
  }
  for (const line of [0, 1]) assert(puzzleAuthorPlay({ mode: 'record', puzzle: p, line }).verified)
  checkAuthoredSolution(validateDraft(p), p.id)
  p.alternatives![0].moves = []
  checkAuthoredSolution(validateDraft(p), p.id, 0)
  assert.throws(() => checkAuthoredSolution(p, p.id), /Incomplete solution/)
  p.alternatives![0].decisions = p.decisions
  assert.throws(() => checkAuthoredSolution(validateDraft(p), p.id, 0))
})
