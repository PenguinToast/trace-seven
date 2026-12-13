import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { registry } from '../../registry.ts'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { matchesBoard } from '../../puzzles/conditions.ts'
import { puzzles } from '../../puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { sample } from '../../puzzles/starters.ts'
import { currentSolutionVersion } from '../../puzzles/types.ts'
import { puzzleAuthorPlay } from '../../server/puzzleAuthorPlay.ts'
import { checkPuzzle } from '../../server/puzzleValidation.ts'
import { catalogSolution, migrateSolution, puzzleSolution } from '../../server/puzzleSolution.ts'
import { puzzleChoice, puzzlePlan, puzzleReply } from '../../server/puzzleMoves.ts'

test('A partial draft keeps an open Manegarm prompt even when both timings reach the same board', () => {
  const { solutionVersion: _, ...original } = puzzles.find(p => p.id === 'cover-charge')!
  const old = checkPuzzle(original)
  const mode = 'record'
  const prefix = old.moves.slice(0, 5)
  const prior = puzzleAuthorPlay({ mode, puzzle: old, moves: prefix })
  assert.equal(prior.view.focus?.id, 'manegarm_skunkworks')
  assert.equal(prior.view.window, undefined)
  assert.equal(prior.solutionVersion, undefined)

  const opening = puzzleAuthorPlay({ mode, puzzle: old, moves: [] })
  const { action } = puzzleChoice(opening.view, old.moves[0], old.id)
  const first = puzzleAuthorPlay({ mode, puzzle: old, moves: [], action: { key: action.key } })
  assert.equal(first.solutionVersion, currentSolutionVersion)
  assert.equal(migrateSolution({ ...old, moves: [] }, true).solutionVersion, currentSolutionVersion)
  const partial = { ...old, moves: prefix }
  const resumed = migrateSolution(partial, true)
  assert.equal(resumed, partial)
  const revised = puzzleAuthorPlay({ mode, puzzle: resumed })
  assert.equal(revised.validCount, prefix.length)
  assert.deepEqual(revised.view, prior.view)
  const earlier = { ...old, moves: old.moves.slice(0, 1) }
  assert.equal(migrateSolution(earlier, true).solutionVersion, currentSolutionVersion)
  assert.equal(migrateSolution(earlier), earlier)
  const next = migrateSolution(old)
  assert.deepEqual(next.moves, old.moves)
  assert.equal(next.solutionVersion, currentSolutionVersion)
})

test('A draft keeps its recorded prefix when early priority would undo an opponent rez', () => {
  const old = structuredClone(puzzles.find(p => p.id === 'cover-charge')!)
  delete old.solutionVersion
  old.servers![0].root!.push('mavirus')
  old.corp.credits = 3
  old.moves = old.moves.slice(0, 5)
  const resume = (puzzle: typeof old) => puzzleAuthorPlay({ mode: 'record', puzzle })
  assert.equal(resume(old).view.corp.credits, 0)
  assert.equal(resume({ ...old, solutionVersion: currentSolutionVersion }).view.corp.credits, 3)
  assert.equal(migrateSolution(old, true), old)
})

test('Bundled lines migrate from older catalogs including the automatic Arissana install', async () => {
  for (const p of puzzles) {
    const { solutionVersion, ...original } = p
    if (p.id === 'leapfrog') {
      original.moves = original.moves.filter((_, i) => i !== 3)
      const custom = { ...original, solutionVersion: 5, title: 'Edited' }
      assert.equal(await catalogSolution(custom), custom)
      assert.equal(puzzleSolution(custom).views.at(-1)?.winner, 'runner')
    }
    assert.equal(solutionVersion, currentSolutionVersion)
    assert.deepEqual(await catalogSolution(original), p, p.id)
    assert.deepEqual(await catalogSolution({ ...original, solutionVersion: 4 }), p, p.id)
    assert.deepEqual(await catalogSolution({ ...original, solutionVersion: 5 }), p, p.id)
    for (let version = 6; version < currentSolutionVersion; version++)
      assert.deepEqual(await catalogSolution({ ...p, solutionVersion: version }), p, p.id)
  }
})

test('Walkthroughs show a committed choice at the step where it was made and keep a canceled choice private', () => {
  const p = structuredClone(puzzles.find(p => p.id === 'cover-charge')!)
  const tape = puzzleSolution(p)
  assert.match(tape.decisions[6], /pay 5 credits/i)
  const stored = playbackTape(tape)
  const toll = stored.steps[6].move
  assert.ok(toll.kind === 'choice' && toll.mode === 'pay' && toll.credits === 5)
  assert.deepEqual(stored.steps[7].move, { kind: 'private', actor: 'corp' })
  const { views } = restorePlayback(stored)
  assert.equal(views[6].runner.credits, views[5].runner.credits)
  assert.equal(views[7].runner.credits, views[6].runner.credits - 5)

  // A rez cancels the Runner's intention to end the run. Only the new
  // choice, made after that interruption, pays Manegarm.
  p.servers![0].root!.push('mavirus')
  p.corp.credits = 3
  p.moves.splice(5, 0, { kind: 'choice', actor: 'runner', source: { id: 'manegarm_skunkworks' }, purpose: 'mode', mode: 'end' })
  const interrupted = puzzleSolution(p)
  assert.deepEqual(interrupted.moves![6], { kind: 'pass', actor: 'runner' })
  assert.match(interrupted.decisions[6], /pass priority/i)
  assert.ok(interrupted.moves!.some(m => m.kind === 'choice' && m.mode === 'pay'))
  assert.equal(interrupted.views.at(-1)?.winner, 'runner')
})

test('Version 2 recordings keep the separate turn-start decision when a new line can answer before the trigger', () => {
  const p = puzzles.find(p => p.id === 'eviction-notice')!
  const opening = {
    ...p,
    servers: [{ ...p.servers![0], root: [{ id: 'clearinghouse', rezzed: true, counters: { advancement: 5 } }] }],
    moves: [p.moves[0], p.moves[2], p.moves.at(-1)!],
  }
  for (const solutionVersion of [2, currentSolutionVersion]) {
    const saved = checkPuzzle({ ...opening, solutionVersion })
    const board = puzzleAuthorPlay({ mode: 'record', puzzle: saved, moves: saved.moves.slice(0, -1) })
    assert.equal(board.view.focus?.id, 'clearinghouse')
    assert.equal(board.view.window, solutionVersion === 2 ? undefined : 'start-window')
    assert.equal(board.solutionVersion, solutionVersion)
    assert.equal(puzzleSolution(saved).views.at(-1)?.winner, 'corp')
  }
})

test('A version 3 Holo Man recording keeps its explicit pass and destination after migration', () => {
  const p = puzzles.find(p => p.id === 'eviction-notice')!
  const actor = 'corp', card = { id: 'offworld_office' }, source = { id: 'the_holo_man' }
  const old = checkPuzzle({
    ...p, solutionVersion: 3, target: { kind: 'score' },
    servers: [{ ...p.servers![0], root: [{ ...card, counters: { advancement: 3 } }, { ...source, rezzed: true }] }],
    moves: [
      { kind: 'credit', actor }, { kind: 'end-turn', actor }, { kind: 'pass', actor },
      { kind: 'choice', actor, purpose: 'moveUpgrade', server: 'hq', source },
      { kind: 'advance', actor, card, credits: 1 }, { kind: 'score', actor, card },
    ],
  })
  const moves = old.moves.slice(0, 2)
  const next = migrateSolution(old)
  assert.equal(next.solutionVersion, currentSolutionVersion)
  assert.deepEqual(next.moves, old.moves)
  assert.equal(puzzleAuthorPlay({ mode: 'record', puzzle: old, moves }).view.earlyChoice, undefined)
  assert.equal(puzzleAuthorPlay({ mode: 'record', puzzle: next, moves }).view.earlyChoice?.id, source.id)
  assert.equal(puzzleSolution(next).views.at(-1)?.winner, actor)
})

test('A version 4 draft keeps its open priority window before the La Costa pick', () => {
  const p = puzzles.find(p => p.id === 'eviction-notice')!
  const actor = 'corp', card = { id: 'offworld_office' }
  const old = checkPuzzle({
    ...p, solutionVersion: 4, target: { kind: 'score' },
    servers: [{ ...p.servers![0], root: [{ ...card, counters: { advancement: 3 } }, { id: 'la_costa_grid', rezzed: true }] }],
    moves: [
      { kind: 'credit', actor }, { kind: 'end-turn', actor }, { kind: 'pass', actor },
      { kind: 'select', actor, purpose: 'advance', targets: [card] }, { kind: 'score', actor, card },
    ],
  })
  const partial = { ...old, moves: old.moves.slice(0, 2) }
  const resumed = migrateSolution(partial, true)
  assert.equal(resumed, partial)
  const next = migrateSolution(old)
  assert.equal(next.solutionVersion, currentSolutionVersion)
  assert.deepEqual(next.moves, old.moves)
  const resume = (puzzle: typeof old) => puzzleAuthorPlay({ mode: 'record', puzzle, moves: partial.moves })
  assert.equal(resume(old).view.earlyChoice, undefined)
  assert.deepEqual(resume(resumed).view, resume(old).view)
  assert.equal(resume(next).view.earlyChoice?.id, 'la_costa_grid')
})

test('Previously published puzzles replay automatic payments without relaxing validation or replacing edited puzzles', async () => {
  for (const id of ['service-entrance', 'leapfrog']) {
    const seed = puzzles.find(p => p.id === id)!
    const { solutionVersion: _, ...original } = seed
    const previous = { ...original, moves: seed.moves.filter((m, i) => m.kind !== 'pay' && !(id === 'leapfrog' && i === 3)) }
    const tape = puzzleSolution(await catalogSolution(previous))
    assert.equal(tape.views.at(-1)?.winner, 'runner')
    assert.ok(tape.moves?.some(m => m.kind === 'pay'))
    assert.throws(() => checkPuzzle(previous), /Unknown move/)
    const edited = await catalogSolution({ ...previous, title: 'Edited' })
    assert.throws(() => puzzleSolution(edited), /Unknown move/)
  }
})

test('A puzzle records a whole funding split in one step and rejects a different source or total', () => {
  const p = structuredClone(puzzles.find(p => p.id === 'service-entrance')!)
  const payment = p.moves.find(m => m.kind === 'pay')!
  payment.credits = 2
  payment.remaining = [{ account: 'pool', credits: 1 }]
  const tape = puzzleSolution(checkPuzzle(p))
  const replay = restorePlayback(JSON.parse(JSON.stringify(playbackTape(tape))))
  assert.equal(replay.views.at(-1)?.winner, 'runner')
  assert.deepEqual(replay.moves?.find(m => m.kind === 'pay')?.remaining, payment.remaining)
  payment.remaining[0].account = 'run'
  assert.throws(() => checkPuzzle(p), /Invalid payment/)
  payment.remaining[0] = { account: 'pool', credits: 0 }
  assert.throws(() => checkPuzzle(p), /unavailable/)
})

test('a recorded automatic payment stays on version 6 when a new line must choose whether to save Stealth', () => {
  const old = structuredClone(puzzles.find(p => p.id === 'cover-charge')!)
  old.solutionVersion = 6
  old.rig = [{ id: 'touchstone', counters: { credit: 3 } }]
  old.runner.credits = 12
  old.runner.deck = ['afterimage']
  assert.equal(migrateSolution(old), old)
  const end = puzzleSolution(old).views.at(-1)!
  assert.equal(end.winner, 'runner')
  assert.equal(end.runner.credits, 10)
  assert.equal(end.rig[0].counters?.credit, 4)

  const current = { ...old, solutionVersion: currentSolutionVersion, moves: [...old.moves] }
  current.moves.splice(6, 0, {
    kind: 'pay', actor: 'runner', account: 'card', source: { id: 'touchstone' }, credits: 3,
    remaining: [{ account: 'pool', credits: 2 }],
  })
  const replay = restorePlayback(playbackTape(puzzleSolution(checkPuzzle(current))))
  assert.equal(replay.views.at(-1)?.winner, 'runner')
  assert.equal(replay.views.at(-1)?.runner.credits, 13)
  assert.equal(replay.views.at(-1)?.rig[0].counters?.credit, 1)
})

test('a recorded install keeps its automatic spend while a new line can preserve the incoming bonus', () => {
  const old = structuredClone(puzzles.find(p => p.id === 'cover-charge')!)
  old.solutionVersion = 7
  old.rig = [{ id: 'paladin_poemu', counters: { credit: 1 } }]
  old.runner.hand!.push('the_twinning')
  old.runner.credits = 6
  old.clicks = 3
  old.moves.unshift({ kind: 'install', actor: 'runner', card: { id: 'the_twinning' }, credits: 3 })
  assert.equal(migrateSolution(old), old)
  const prior = puzzleSolution(old)
  assert.equal(prior.views[1].runner.credits, 4)
  assert.equal(prior.views.at(-1)?.winner, 'runner')

  const current = { ...old, solutionVersion: currentSolutionVersion, moves: [...old.moves] }
  current.moves.splice(1, 0, {
    kind: 'pay', actor: 'runner', account: 'card', source: { id: 'paladin_poemu' }, credits: 0,
    remaining: [{ account: 'pool', credits: 3 }],
  })
  const solution = puzzleSolution(checkPuzzle(current))
  assert.deepEqual(solution.views[1].funding?.sources.map(s => s.suggested), [1, 2])
  const replay = restorePlayback(playbackTape(solution))
  assert.equal(replay.moves?.[2].kind, 'pay')
  assert.equal(replay.views[2].runner.credits, 3)
  assert.equal(replay.views.at(-1)?.winner, 'runner')
})

test('a draft with only an opponent install keeps the original payment prompt', () => {
  const p = sample('corp', s => s)
  p.active = 'runner'
  p.runner.hand = ['the_twinning']
  p.rig = [{ id: 'paladin_poemu', counters: { credit: 3 } }]
  const capture = (puzzle: typeof p) => puzzleAuthorPlay({ puzzle, mode: 'record', capture: true })
  const offer = capture(p).offer!
  p.decisions = [{ at: offer.step.at, move: offer.options.find(o => o.move.kind === 'install')!.move }]
  const old = { ...p, solutionVersion: 8 }
  const resumed = migrateSolution(old, true)
  assert.equal(resumed, old)
  const funding = (puzzle: typeof p) => capture(puzzle).view.funding!.sources.map(s => s.suggested)
  assert.deepEqual(funding(resumed), [0, 3])
  assert.deepEqual(funding(p), [3, 0])
})

test('A solution identifies the intended copy independently of captions, button order and puzzle seed', () => {
  const p = puzzles.find(p => p.id === 'pocket-change')!
  const [v] = puzzleSolution({ ...p, id: 'another-pocket' }).views
  const actions = [...v.actions].reverse().map(a => ({ ...a, label: '', labelMessage: undefined }))
  const step = p.moves[0]
  const { action } = puzzleChoice({ ...v, actions }, step, p.id)
  assert.equal(action.card, v.corp.discard[0].uid)
  assert.notEqual(action.card, v.corp.hand[0].uid)
  assert.throws(() => puzzleChoice(v, { kind: 'play', card: { id: 'petty_cash' }, actor: 'corp', credits: 3 }, p.id),
    /archives\.1/)
  const duplicate = { ...action, key: 'another-button' }
  assert.throws(() => puzzleChoice({ ...v, actions: [...actions, duplicate] }, step, p.id), /Ambiguous move/)
})

test('Every demonstration plays legal moves to a win and only shows the solving seat', () => {
  assert.equal(new Set(puzzles.map(p => p.id)).size, puzzles.length)
  for (const puzzle of puzzles) checkPuzzle(puzzle)
  for (const p of puzzles) for (let line = 0; line <= (p.alternatives?.length ?? 0); line++) {
    const tape = puzzleSolution(p, line)
    assert.equal(tape.views[0].winner, undefined, p.id)
    assert.equal(tape.views.at(-1)?.winner, p.side, p.id)
    assert.equal(tape.decisions.length, tape.views.length)
    const recording = playbackTape(tape)
    const restored = restorePlayback(JSON.parse(JSON.stringify(recording)))
    assert.equal(restored.views.at(-1)?.winner, p.side, p.id)
    assert.equal(restored.views.length, tape.views.length, p.id)
    if (p.id === 'cold-call') {
      const remembered = restored.views.map(v => v.servers.flatMap(s => s.root).some(f =>
        !f.id && f.seenId === 'manegarm_skunkworks'))
      assert.equal(remembered[0], false)
      assert.ok(remembered.includes(true))
    }
    for (const { move } of recording.steps) {
      assert.notEqual(move.kind, 'legacy', p.id)
      if (move.kind !== 'opening' && move.actor !== p.side)
        assert.deepEqual(move, { kind: 'private', actor: move.actor }, p.id)
    }
    for (const [i, v] of tape.views.entries()) {
      assert.equal(v.side, p.side)
      if (p.side === 'runner') for (const server of v.servers) {
        for (const f of [...server.ice, ...server.root]) {
          if (f.id && !f.rezzed && !f.facedown && cards[f.id].type !== 'agenda')
            assert.ok(registry[f.id].faceup, p.id + ' shows an unrezzed ' + f.id + ' at step ' + i)
        }
      }
      if (v.decision && v.decision !== p.side && !v.winner) {
        assert.equal(tape.decisions[i + 1], v.decision + ' decision')
        assert.deepEqual(v.actions, [])
      }
    }
  }
})

test('Every opponent plan needs distinct, playable replies and a winning continuation', () => {
  const p = puzzles.find(p => p.id === 'match-point')!
  const line = p.alternatives![0]
  const [first, second] = line.replies!
  const validate = (replies: unknown[], moves = line.moves) => checkPuzzle({ ...p, alternatives: [{ replies, moves }] })
  assert.throws(() => validate([first, first]), /duplicate action window/)
  assert.throws(() => validate([...p.replies!].reverse()), /duplicate opponent plan/)
  assert.throws(() => validate([{ ...first, move: p.moves[0] }]), /Expected a decision by runner/)
  assert.throws(() => validate([first, { ...second, move: { ...second.move, server: 'remote9' } }]), /reply 2 · Unknown move/)
  assert.throws(() => validate([first, second, { ...first, clicks: 6 }]), /Unplayed reply/)
  assert.throws(() => validate([first, second], p.moves), /Invalid solution|Unknown move/)
  assert.throws(() => validate([second]), /first reply window/)
  for (const preferWhen of [
    { all: [] }, { any: [{ zone: 'rig', atMost: -1 }] },
    { zone: 'rig', equals: 0, atLeast: 1 }, { zone: 'ice', equals: 2 },
    { zone: 'ice', server: 'remote1', id: 'akhet', equals: 0 },
    { zone: 'ice', server: 'remote1', position: 1, equals: 0 },
    { zone: 'rig', uid: 'rig.1', equals: 1 },
    { zone: 'stack', counter: 'virus', equals: 0 }, { side: 'corp', resource: 'tags', equals: 0 },
    { side: 'runner', resource: 'credits', zone: 'grip', atMost: 1 },
  ]) assert.throws(() => checkPuzzle({ ...p, preferWhen }), /preferWhen/)
  // Both demonstrations have two ice. A preference that always picks
  // Cleaver there makes the advertised Unity continuation unreachable.
  assert.throws(() => checkPuzzle({ ...p, preferWhen: { zone: 'ice', server: 'remote1', equals: 2 } }), /Unreachable opponent plan/)
})

test('reply conditions count copies within a pile range and sum counters across installed cards', () => {
  const p = puzzles.find(p => p.id === 'last-word')!
  const setup = { ...p, corp: { ...p.corp, deck: ['hedge_fund', 'ping', 'hedge_fund'] } }
  const { corp, runner } = puzzleDecks(setup)
  const v = new Match(puzzleSeed(p), corp, runner, undefined, setup).project('omni')
  assert.ok(matchesBoard(v, { all: [
    { zone: 'rd', card: 'hedge_fund', equals: 2 },
    { zone: 'rd', card: 'hedge_fund', count: 2, equals: 1 },
    { zone: 'rd', card: 'hedge_fund', start: 3, equals: 1 },
    { zone: 'rig', counter: 'power', atLeast: 3 },
    { zone: 'rig', card: 'endurance', counter: 'power', equals: 0 },
    { any: [{ side: 'runner', resource: 'credits', atLeast: 2 }, { side: 'corp', resource: 'credits', atMost: 0 }] },
  ] }))
  assert.ok(!matchesBoard(v, { zone: 'rig', card: 'cataloguer', counter: 'power', atLeast: 3 }))
  assert.ok(matchesBoard(v, { zone: 'ice', server: 'hq', equals: 0 }))
  assert.ok(!matchesBoard(v, { zone: 'ice', server: 'remote1', equals: 0 }))
})

test('A missing breaker permits the other plan, and a failed install cannot force a follow-up run', () => {
  const p = puzzles.find(p => p.id === 'match-point')!
  const plan = puzzlePlan(p, 1)
  for (const hand of [['cleaver'], []]) {
    const position = { ...p, runner: { ...p.runner, hand } }
    const { corp, runner } = puzzleDecks(position)
    const g = new Match(puzzleSeed(p), corp, runner, undefined, position)
    for (const kind of ['advance', 'end-turn'])
      g.apply('corp', g.project('corp').actions.find(a => a.kind === kind)!.key)
    const memory = {}
    const view = g.project('runner')
    const board = () => g.project('omni')
    const key = puzzleReply(view, plan, memory, board)?.key
    if (hand.length) {
      assert.equal(view.actions.find(a => a.key === key)?.id, 'cleaver')
    } else {
      assert.equal(key, undefined)
      g.apply('runner', view.actions.find(a => a.kind === 'credit')!.key)
      const next = g.project('runner')
      assert.ok(next.actions.some(a => a.kind === 'run' && a.server === 'remote1'))
      assert.equal(puzzleReply(next, plan, memory, board), undefined)
    }
  }
})
