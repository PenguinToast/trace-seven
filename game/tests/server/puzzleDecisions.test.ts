import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { recordReply, withLines } from '../../puzzles/author.ts'
import { puzzles } from '../../puzzles/index.ts'
import { puzzleSelection, puzzlePayment } from '../../puzzles/recording.ts'
import { sample } from '../../puzzles/starters.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { alignTimeline, branchBefore, timeline } from '../../puzzles/timeline.ts'
import { currentSolutionVersion, type PuzzleDecision, type PuzzleMove } from '../../puzzles/types.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { puzzleChoice, puzzleMoment, puzzlePlan, puzzleReply } from '../../puzzles/moves.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'
import { checkAuthoredSolution, checkPuzzle, validateDraft } from '../../server/puzzleValidation.ts'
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

test('A resumed opponent opening reviews a new install payment before the solver makes a move', () => {
  let puzzle = sample('corp', s => s)
  puzzle.active = 'runner'
  puzzle.clicks = 2
  puzzle.runner.hand = ['the_twinning']
  puzzle.rig = [{ id: 'paladin_poemu', counters: { credit: 3 } }]
  const mode = 'record'
  const capture = () => puzzleAuthorPlay({ mode, puzzle, capture: true })
  const seek = (stop: number) => puzzleAuthorPlay({ mode, puzzle, stop })
  function record(board: ReturnType<typeof capture>, move: PuzzleMove) {
    const { at } = board.offer!.step
    puzzle = withLines(puzzle, recordReply(puzzle, 0, board, { at, move }, false).lines)
  }
  record(capture(), credit)
  puzzle.solutionVersion = 7
  record(seek(0), credit)
  assert.deepEqual(puzzle.decisions![0].move, credit)
  const install = capture()
  const move = install.offer!.options.find(o => o.move.kind === 'install')!.move
  record(install, move)
  record(seek(1), move)
  assert.deepEqual(puzzle.decisions![1].move, { ...move, resumeTiming: currentSolutionVersion })
  const payment = capture(), { view } = payment
  const split = puzzlePayment(view, view.actions.find(a => a.mode === 0)!.key, [
    { source: view.funding!.sources[0].uid!, amount: 0 }, { source: 'pool', amount: 3 },
  ])!
  record(payment, split.move)
  assert.deepEqual(puzzle.decisions![2].move, split.move)
  let result = puzzleAuthorPlay({ mode, puzzle })
  assert.equal(result.view.runner.credits, 3)
  for (const kind of ['continue', 'advance', 'score']) {
    const key = result.view.actions.find(a => a.kind === kind)!.key
    result = puzzleAuthorPlay({ mode, puzzle, action: { key } })
    puzzle.moves = result.moves
  }
  assert(result.verified)
  const saved = validateDraft(JSON.parse(JSON.stringify(puzzle)))
  assert.equal(puzzleSolution(saved).views.at(-1)?.winner, 'corp')
})

test('A Runner author can capture a Corp reply, branch from it and change the opening without losing the first win', () => {
  const { p } = firstApproach()
  const mode = 'record'
  const start = puzzleAuthorPlay({ mode, puzzle: p })
  const key = puzzleChoice(start.view, run, p.id).action.key
  const paused = puzzleAuthorPlay({ mode, puzzle: p, action: { key }, capture: true, includeLog: true })
  assert.equal(paused.view.side, 'corp')
  assert.deepEqual(paused.log, paused.view.logMessages)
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

test('An opponent menu keeps every choice even when the replay facts coincide', () => {
  const p = sample('runner', s => s)
  p.active = 'corp'
  p.clicks = 1
  p.corp.identity = 'hyoubu_institute_absolute_clarity'
  p.runner.hand = ['sure_gamble']
  p.servers![1].ice = []
  const capture = () => puzzleAuthorPlay({ mode: 'record', puzzle: p, capture: true }).offer!
  const start = capture()
  const ability = start.options.find(o => o.move.kind === 'ability')!
  p.decisions = [{ at: start.step.at, move: ability.move }]
  const offer = capture()
  assert.equal(offer.options.length, 2)
  const [grip, stack] = offer.options
  const { variant, ...ambiguous } = grip.move
  assert(variant)
  assert.notEqual(stack.move.variant, variant)
  const reordered = { ...offer.board, actions: offer.board.actions.toReversed() }
  const relabeled = { ...reordered, actions: reordered.actions.map(a => ({
    ...a, labelMessage: undefined, label: 'Same caption',
  })) }
  assert.equal(puzzleChoice(relabeled, grip.move, p.id).action.key, grip.key)
  assert.equal(puzzleChoice(relabeled, stack.move, p.id).action.key, stack.key)
  assert.equal(puzzleChoice(reordered, grip.move, p.id).action.key, grip.key)
  assert.throws(() => puzzleChoice(reordered, ambiguous, p.id), /Ambiguous/)
  assert.throws(() => puzzleChoice({ ...reordered, actions: reordered.actions.slice(0, 1) }, grip.move, p.id))
  for (const [option, card] of [[grip, 'Sure Gamble'], [stack, 'Unity']] as const) {
    const puzzle = checkPuzzle(JSON.parse(JSON.stringify({
      ...p, id: 'reveal-from', moves: [run, ...finish],
      decisions: [...p.decisions, { at: offer.step.at, move: option.move }],
    })))
    const end = puzzleSolution(puzzle).views.at(-1)!
    assert(end.log.some(line => line.includes('reveals ' + card)))
  }
})

test('A defense can stop after a reply or record a loss, while the demonstration always wins', () => {
  const { p, at } = firstApproach()
  p.clicks = 2
  p.runner.credits = 0
  p.defense = true
  p.moves = [run]
  p.decisions = [{ at, move: rez, when: { side: 'runner', resource: 'credits', equals: 0 } }]
  const review = () => puzzleAuthorPlay({ mode: 'record', puzzle: p })
  assert(review().verified)
  assert.throws(() => checkAuthoredSolution(p, p.id), /winning solution/)
  p.alternatives = [{ moves: [credit, run, ...finish], decisions: [{ at, move: leave }] }]
  checkAuthoredSolution(validateDraft(p), p.id)
  assert.equal(review().view.winner, undefined)
  p.moves.push({ kind: 'pass', actor: 'runner' }, credit, { kind: 'end-turn', actor: 'runner' })
  const loss = review()
  assert(loss.verified)
  assert.equal(loss.view.winner, 'corp')
  const saved = checkPuzzle(JSON.parse(JSON.stringify(p)))
  assert.equal(puzzleSolution(saved).views.at(-1)?.winner, 'runner')
  assert.throws(() => checkPuzzle({ ...saved, defense: undefined }), /Invalid solution/)
  assert.throws(() => checkPuzzle({ ...saved, decisions: [{ at }] }), /Record at least one/)
  assert.throws(() => checkPuzzle({ ...saved, moves: [] }), /Unplayed reply/)
  assert.throws(() => validateDraft({ ...saved, defense: 'true' }))
})

test('A defense shares earlier replies but cannot displace a winning reply on a tie', () => {
  const { p, at, game, play, view } = firstApproach()
  const first = { at, move: leave }, next = { ...at, occurrence: 2 }
  p.moves = [run, jack, credit, run, ...finish]
  p.decisions = [first, { at: next, move: leave }]
  const rule: PuzzleDecision = { at: next, move: rez }
  p.alternatives = [{ defense: true, moves: [run, jack, run], decisions: [first, rule] }]
  assert.throws(() => checkAuthoredSolution(p, p.id), /Unreachable opponent plan/)
  rule.when = { side: 'runner', resource: 'credits', equals: 5 }
  checkAuthoredSolution(p, p.id)
  const plan = puzzlePlan(p, 0)
  const memory: Memory = {}
  const reply = (v = view) => puzzleReply(v, plan, memory, () => game.project('omni'))?.key
  assert.equal(reply(), puzzleChoice(view, leave, p.id).action.key)
  play(leave)
  play(jack)
  play(run)
  const second = game.project('corp')
  assert.equal(reply(second), puzzleChoice(second, rez, p.id).action.key)
  assert.equal(memory.puzzle?.line, 1)
  assert.deepEqual(puzzleSolution(p, 1).decisions, puzzleSolution(p, 0).decisions)
  p.alternatives[0].moves.push(breakIce, ...finish)
  assert.throws(() => checkAuthoredSolution(p, p.id), /This line wins/)
})

test('A legacy action plan can defend a different opening when its preference matches', () => {
  const p = structuredClone(puzzles.find(p => p.id === 'match-point')!)
  const defense = p.alternatives![0]
  defense.defense = true
  defense.moves = [p.moves.find(m => m.kind === 'advance')!, { kind: 'end-turn', actor: 'corp' }]
  assert(puzzleAuthorPlay({ mode: 'record', puzzle: p, line: 1 }).verified)
  checkAuthoredSolution(validateDraft(p), p.id)
  delete defense.preferWhen
  assert.throws(() => checkAuthoredSolution(p, p.id), /Unreachable opponent plan/)
})

test('A recorded turn-start order stays queued through a draw prompt and can be canceled', () => {
  const p = sample('corp', s => s)
  p.active = 'runner'
  p.servers!.push(
    { id: 'remote2', root: [{ id: 'csr_campaign', rezzed: true, counters: { credit: 6 } }] },
    { id: 'remote3', root: [{ id: 'public_health_portal', rezzed: true }] },
  )
  const input = { puzzle: p, mode: 'record' }
  const opening = puzzleAuthorPlay({ ...input, capture: true })
  p.decisions = [{ at: opening.offer!.step.at, move: credit }]
  p.moves = [leave]
  const start = puzzleAuthorPlay(input)
  const orderKeys = ['csr_campaign', 'public_health_portal'].map(id => start.view.actions.find(a => a.id === id)!.key)
  const ordered = puzzleAuthorPlay({ ...input, action: { key: orderKeys[0], plan: { orderKeys } } })
  assert.equal(ordered.view.reaction?.queued?.[0].id, 'public_health_portal')
  p.moves = ordered.moves
  const canceled = puzzleAuthorPlay({ ...input, action: { key: 'cancel-order' } })
  assert.equal(canceled.moves.at(-1)?.kind, 'cancel-order')
  assert.equal(canceled.view.reaction?.queued, undefined)
  assert.equal(canceled.view.prompt, ordered.view.prompt)
  let r = ordered
  for (const kind of ['yes', 'advance', 'score']) {
    const key = r.view.actions.find(a => kind === 'yes' ? a.answer : a.kind === kind)!.key
    r = puzzleAuthorPlay({ ...input, action: { key } })
    p.moves = r.moves
  }
  assert(r.verified)
  const tape = puzzleSolution(validateDraft(p))
  assert(tape.moves!.some(m => m.kind === 'order'))
  assert(tape.moves!.every(m => !('bundle' in m) && !('variant' in m)))
})

test('Installation and discards use the same complete selection as live play, including duplicate copies', () => {
  const p = sample('corp', s => s)
  p.corp.hand = ['ping', ...Array<string>(8).fill('hedge_fund')]
  p.servers![1].ice = ['maskirovka', 'maskirovka']
  p.turns = 2
  const { corp, runner } = puzzleDecks(p)
  const game = new Match(puzzleSeed(p), corp, runner, undefined, p)
  const mode = 'record'
  const start = puzzleAuthorPlay({ puzzle: p, mode }).view
  const ice = start.servers.find(s => s.id === 'remote1')!.ice
  const key = start.actions.find(a => a.server === 'remote1' && a.id === 'ping')!.key
  const plan = { trashInstalled: [ice[1].uid] }
  game.apply('corp', key, plan)
  const installed = puzzleAuthorPlay({ puzzle: p, mode, action: { key, plan } })
  assert.deepEqual(installed.view.servers, game.project('corp').servers)
  assert.equal(installed.moves.length, 1)
  const { record } = puzzleChoice(start, installed.moves[0], p.id)
  assert.equal(record.kind, 'install')
  assert.equal(record.credits, start.corp.credits - installed.view.corp.credits)
  p.moves = installed.moves
  const end = installed.view.actions.find(a => a.kind === 'end-turn')!
  const discards = installed.view.corp.hand.slice(-end.discardCount!).map(c => c.uid)
  assert.equal(discards.length, 2)
  const invalid = puzzleAuthorPlay({ puzzle: p, mode, action: { key: end.key, plan: { discards: discards.slice(0, 1) } } })
  assert(invalid.error)
  assert.deepEqual(invalid.moves, p.moves)
  game.apply('corp', end.key, { discards })
  const done = puzzleAuthorPlay({ puzzle: p, mode, capture: true, action: { key: end.key, plan: { discards } } })
  assert.equal(done.moves.length, 2)
  const discarded = (done.offer?.board ?? done.view).corp.discard
  assert.deepEqual(discarded.map(c => c.uid), game.project('corp').corp.discard.map(c => c.uid))
  const saved = validateDraft({ ...p, id: 'changed-seed', moves: done.moves })
  assert.equal(puzzleAuthorPlay({ puzzle: saved, mode }).validCount, 2)
  assert.throws(() => validateDraft({ ...p, moves: [{ ...p.moves[0], bundle: { orderKeys: p.moves } }] }))
})

test('The opponent can script a bundled discard and falls back when the hand size changes', () => {
  const p = sample('corp', s => s)
  p.active = 'runner'
  p.rig = []
  p.runner.hand = Array<string>(7).fill('sure_gamble')
  const input = { mode: 'record', puzzle: p, capture: true }
  const initial = puzzleAuthorPlay(input).offer!
  p.decisions = [{ at: initial.step.at, move: credit }]
  const { view, offer } = puzzleAuthorPlay(input)
  const first = offer!.options.find(o => o.move.kind === 'end-turn')!
  const discards = view.runner.hand.slice(0, 2).map(c => c.uid)
  const move = puzzleSelection(view, first.key, { discards }, offer!.options)!
  p.decisions.push({ at: offer!.step.at, move })
  const reviewed = puzzleAuthorPlay({ ...input, capture: false })
  assert.deepEqual(reviewed.view.runner.discard.map(c => c.uid), discards)
  p.runner.hand.pop()
  const changed = puzzleAuthorPlay(input)
  assert.equal(changed.offer?.step.rule, undefined)
  assert.equal(changed.view.actions.find(a => a.kind === 'end-turn')?.discardCount, 1)
})

test('Moving Hush before the run changes the matching Corp reply on that ice', () => {
  const p = sample('runner', s => s)
  p.servers![0].ice = [{ id: 'kessleroid', hosted: ['hush'] }]
  p.servers![1].ice = [{ id: 'maskirovka', rezzed: false }]
  const { at } = puzzleAuthorPlay({ mode: 'record', puzzle: p, moves: [run], stop: 0 }).offer!.step
  p.moves = [run, breakIce, ...finish]
  p.decisions = [{ at, move: rez }]
  p.alternatives = [{
    moves: [{ kind: 'ability', actor: 'runner', source: { id: 'hush' } }, run, ...finish],
    decisions: [{ at, move: leave, when: {
      zone: 'ice', server: 'remote1', hosts: [{ id: 'maskirovka', position: 1 }], card: 'hush', equals: 1,
    } }],
  }]
  checkAuthoredSolution(validateDraft(p), p.id)
  const replay = puzzleSolution(p, 1)
  assert(replay.views.every(v => !v.servers.find(s => s.id === 'remote1')?.ice[0]?.id))
  assert.equal(replay.views.at(-1)?.winner, 'runner')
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
  p.alternatives.push({
    defense: true, moves: [{ actor: 'runner', kind: 'draw' }, run],
    decisions: [{ at, move: leave, when: { zone: 'grip', card: 'unity', equals: 1 } }],
  })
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
    // Solvers can still win after a defense by playing an unrecorded continuation.
    for (const move of line.defense ? [...line.moves, ...finish] : line.moves) {
      const snap = await ready()
      const { action } = puzzleChoice(snap.view, move, 'Solver')
      await player.send('move', { ...game.stamp(snap), key: action.key })
    }
    const solved = await ready()
    assert.equal(solved.view.winner, 'runner')
    const tape = await player.send('puzzleSolution', { match })
    assert.deepEqual(tape.decisions, puzzleSolution(p, line.defense ? 0 : i, publication.id).decisions)
    if (i < p.alternatives.length) await player.send('rewind', { ...game.stamp(solved), to: 0 })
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

test('Compare aligns the same Corp decision and the same solver moves across different openings', () => {
  const { p, at } = firstApproach()
  p.runner.credits = 4
  p.moves = [credit, run, breakIce, ...finish]
  p.decisions = [{ at, move: rez }]
  const other = {
    moves: [credit, credit, run, ...finish],
    decisions: [{ at, move: leave, when: { side: 'runner', resource: 'credits', atLeast: 6 } } satisfies PuzzleDecision],
  }
  p.alternatives = [other]
  const replay = (line: number) => puzzleAuthorPlay({ mode: 'record', puzzle: p, line })
  const a = timeline(p, replay(0)), b = timeline(other, replay(1))
  const aligned = alignTimeline(a, b)
  assert.equal(aligned.shared.length, 1)
  assert.equal(aligned.shared[0], a[0])
  assert.deepEqual(aligned.rows.map(([one, two]) => [one && a.indexOf(one), two && b.indexOf(two)]), [
    [undefined, 1], [1, 2], [2, 3], [3, undefined], [4, 4], [5, 5],
  ])
  assert.equal(a[2].kind, 'opponent')
  assert.equal(a[2].after, 2)
  assert.equal(b[3].after, 3)
  assert.deepEqual(a[2].state, { turn: 1, active: 'runner', runner: 5, corp: 5, card: 'maskirovka' })
  assert.equal(b[3].state?.runner, 6)
  assert.equal(a[3].state?.corp, 2)
  assert.equal(a[3].state?.card, 'cleaver')
})

test('Compare pairs alternate solver choices without hiding a timing change or an extra move', () => {
  const a = timeline({ moves: [credit, run] })
  const b = timeline({ moves: [{ actor: 'runner', kind: 'draw' }, { ...run, resumeTiming: 3 }, jack] })
  const aligned = alignTimeline(a, b)
  assert.deepEqual(aligned.shared, [])
  assert.deepEqual(aligned.rows, [[a[0], b[0]], [a[1], b[1]], [undefined, b[2]]])
})

test('A solver fork keeps earlier replies and may demonstrate another win against the same plan', () => {
  const { p, at } = firstApproach()
  p.moves = [run, ...finish]
  p.decisions = [{ at, move: leave, repeat: true }]
  const steps = timeline(p, puzzleAuthorPlay({ mode: 'record', puzzle: p }))
  const { lines, index } = branchBefore(p, 0, steps[2])
  assert.deepEqual(lines[index].moves.slice(), [run])
  assert.deepEqual(lines[index].decisions, p.decisions)
  const fork = withLines(p, lines)
  checkAuthoredSolution(fork, p.id, 0)
  lines[index].moves.push(jack, run, ...finish)
  checkAuthoredSolution(validateDraft(JSON.parse(JSON.stringify(fork))), p.id)
  assert.deepEqual(fork.moves, [run, ...finish])
  assert(puzzleSolution(fork, 1, p.id).moves?.some(move => move.kind === 'jack-out'))
  assert(!puzzleSolution(fork, 0, p.id).moves?.some(move => move.kind === 'jack-out'))
})

test('An opening fork can leave Architect in charge on both lines, but an identical copy cannot publish', () => {
  const p = sample('runner', s => s)
  p.moves = [run, breakIce, ...finish]
  const { lines, index } = branchBefore(p, 0)
  assert.equal(lines[index].moves.length, 0)
  lines[index].moves = p.moves.slice()
  const fork = withLines(p, lines)
  checkAuthoredSolution(fork, p.id, 0)
  assert.throws(() => checkAuthoredSolution(fork, p.id, 1))
  assert.throws(() => checkAuthoredSolution(fork, p.id))
  lines[index].moves.unshift(credit)
  const saved = validateDraft(JSON.parse(JSON.stringify(fork)))
  checkAuthoredSolution(saved, p.id)
  assert(puzzleSolution(saved, index, p.id).moves?.some(move => move.kind === 'credit'))
})

test('A later reply on a solver fork preserves an earlier Architect win at the same ice', () => {
  const { p, at } = firstApproach()
  p.moves = [run, breakIce, ...finish]
  const { lines, index } = branchBefore(p, 0)
  lines[index].moves = [credit, run]
  const puzzle = withLines(p, lines)
  const original = puzzleAuthorPlay({ mode: 'record', puzzle, line: 0 })
  assert(original.verified)
  const paused = puzzleAuthorPlay({ mode: 'record', puzzle, line: index, capture: true })
  assert.deepEqual(paused.offer?.step.at, at)
  // An unconditional pass competes with the old win. A pass conditioned on
  // the extra credit already leaves the five-credit opening to Architect.
  for (const conditional of [true, false]) {
    const rule: PuzzleDecision = { at, move: leave }
    if (conditional) rule.when = { side: 'runner', resource: 'credits', atLeast: 6 }
    const saved = recordReply(puzzle, index, paused, rule, false, [original]).lines
    assert.deepEqual(saved[0].decisions, conditional ? [] : [{ at }])
    assert.deepEqual(puzzle.decisions, [])
    saved[index].moves = [...saved[index].moves, ...finish]
    checkAuthoredSolution(validateDraft(withLines(puzzle, saved)), p.id)
  }
})

test('Several legacy replies between turns have separate stops and preserve their order at a fork', () => {
  const p = puzzles.find(p => p.id === 'branch-office')!
  const result = puzzleAuthorPlay({ mode: 'record', puzzle: p, moves: p.moves.slice(0, 6), stop: 2 })
  const steps = timeline(p, result)
  const choices = steps.filter(s => s.kind === 'opponent')
  assert.deepEqual(choices.map(s => [s.after, s.stop, s.repliesBefore, !!s.pending]), [
    [6, 0, 0, false], [6, 1, 1, false], [6, 2, 2, true],
  ])
  const { lines, index } = branchBefore(p, 0, choices[2])
  assert.deepEqual(lines[index].replies, p.replies!.slice(0, 2))
  assert.deepEqual(lines[index].preferWhen, p.preferWhen)
  assert.equal(choices[2].state?.corp, 1)
  assert.equal(lines[index].moves.length, 6)
})

test('A repeat follows the same ice once per approach, with an explicit later reply taking precedence', () => {
  const { p, view, game, play, at } = firstApproach()
  p.decisions = [{ at, move: leave, repeat: true }, { at: { ...at, occurrence: 3 }, move: rez }]
  p.moves = [run, jack, run, jack, run, breakIce, ...finish]
  checkAuthoredSolution(validateDraft(p), p.id)
  const plan = puzzlePlan(p, 0), memory: Memory = {}
  const reply = (v = view) => puzzleReply(v, plan, memory, () => game.project('omni'))?.key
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
  const reply = (v = view) => puzzleReply(v, plan, memory, () => game.project('omni'))?.key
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
  p.alternatives![0].moves = p.moves
  checkAuthoredSolution(validateDraft(p), p.id, 0)
  assert.throws(() => checkAuthoredSolution(validateDraft(p), p.id, 1))
})
