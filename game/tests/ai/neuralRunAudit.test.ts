import assert from 'node:assert/strict'
import test from 'node:test'
import { AuditedMatch } from '../../bench/neural/runAudit.ts'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'

// Drive the real Match in lockstep. The recorder must not change the
// projected action sequence, either player's view or the chance cursor.
function pair(servers: Puzzle['servers'], hand = ['overclock', 'sure_gamble'], deck?: string[]) {
  const base = findPuzzle('pressure-test')!
  const puzzle: Puzzle = {
    ...base, clicks: 4, rig: [], servers, runner: { ...base.runner, credits: 6, hand },
    corp: { ...base.corp, credits: 0, deck: deck ?? base.corp.deck, discard: ['hedge_fund', 'sprint'] },
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const game = new AuditedMatch('run-audit', corp, runner, undefined, puzzle)
  const ref = new Match('run-audit', corp, runner, undefined, puzzle)
  function move(match: (a: Action) => boolean) {
    const side = game.actingSeat
    const v = game.project(side)
    assert.deepEqual(v, ref.project(side))
    const a = v.actions.find(match)
    assert.ok(a, JSON.stringify(v.actions))
    if (side === 'runner') game.observeRunner(v)
    game.apply(side, a.key)
    ref.apply(side, a.key)
    assert.equal(game['randomIndex'], ref['randomIndex'])
    assert.equal(game.winCondition, ref.winCondition)
    assert.deepEqual(game.project('runner'), ref.project('runner'))
    assert.deepEqual(game.project('corp'), ref.project('corp'))
  }
  function settle() {
    for (let i = 0; i < 30 && !game.winner; i++) {
      const v = game.project(game.actingSeat)
      if (v.phase === 'action' && !v.run) return
      move(a => a.kind === 'continue' || a.access === 'steal' || a.access === 'leave' || a.pickPurpose === 'access')
    }
  }
  function shuffle() {
    game.shuffle('corp')
    ref.shuffle('corp')
  }
  return { game, move, settle, shuffle }
}

test('The run ledger counts scores on the following Corp turn without turn captions', () => {
  const base = findPuzzle('pressure-test')!
  const position: Puzzle = { ...base, clicks: 1, rig: [],
    corp: { ...base.corp, scored: [], deck: ['hedge_fund', 'sprint'] },
    servers: [{ id: 'remote1', root: [{ id: 'offworld_office', counters: { advancement: 4 } }] }] }
  const { corp, runner } = puzzleDecks(position)
  const g = new AuditedMatch('turn-audit', corp, runner, undefined, { position, restore: () => {} })
  const project = g.transcript.project.bind(g.transcript)
  g.transcript.project = seat => ({ ...project(seat), log: [], logMessages: [] })
  for (const kind of ['credit', 'end-turn', 'score', 'credit', 'credit', 'credit', 'end-turn']) {
    const v = g.project(g.actingSeat)
    if (v.side === 'runner') g.observeRunner(v)
    const move = v.actions.find(a => a.kind === kind)
    assert.ok(move, kind)
    g.apply(v.side, move.key)
  }
  assert.deepEqual(g.runSummary().opportunities[0].nextCorp, { scores: 1, points: 2, servers: ['remote1'], complete: true })
})

test('Only previously observed, retained R&D prints enter the pre-run audit, even after a silent shuffle', () => {
  // Same print on every card. A correct reset cannot use a title change.
  const { game, move, settle, shuffle } = pair([], [], ['hedge_fund', 'hedge_fund'])
  for (let i = 0; i < 3; i++) {
    if (i === 2) shuffle()
    move(a => a.kind === 'run' && a.server === 'rd')
    settle()
  }
  const { runs } = game.runSummary()
  assert.deepEqual(runs.map(r => r.before?.rdSucceeded), [false, true, true])
  assert.deepEqual(runs.map(r => r.before?.rdKnownTop), [undefined, 'hedge_fund', undefined])
  assert.deepEqual(runs.map(r => r.before?.rdRetained), [false, true, false])
  assert.deepEqual(runs.map(r => r.rd.retainedTopRead), [false, true, false])
  assert.deepEqual(runs.map(r => r.rd.knownTopRead), [false, true, false])
  assert.ok(!JSON.stringify(runs[0].before).includes('hedge_fund'))
})

test('R&D counts the first deck access after a root upgrade and separates the next multiaccess card', () => {
  const { game, move, settle } = pair([{ id: 'rd', root: ['manegarm_skunkworks'] }],
    ['jailbreak'], ['manegarm_skunkworks', 'offworld_office'])
  move(a => a.kind === 'play' && a.id === 'jailbreak')
  move(a => a.mode === 'rd' || a.server === 'rd')
  settle()
  move(a => a.kind === 'run' && a.server === 'rd')
  settle()
  const [first, repeat] = game.runSummary().runs
  assert.equal(first.accesses, 3)
  assert.equal(first.steals, 1)
  assert.deepEqual(first.rd, {
    top: 1, further: 1, root: 1, uncertain: 0, firstPrint: 'manegarm_skunkworks',
    knownTopRead: false, retainedTopRead: false,
  })
  assert.equal(repeat.before?.rdKnownTop, 'manegarm_skunkworks')
  assert.equal(repeat.rd.retainedTopRead, true)
  assert.equal(repeat.rd.root, 1)
  assert.equal(repeat.rd.further, 0)
})

test('A stolen top card cannot predict the next copy, even when it has the same title', () => {
  const { game, move, settle } = pair([], [], ['offworld_office', 'offworld_office'])
  for (let i = 0; i < 2; i++) {
    move(a => a.kind === 'run' && a.server === 'rd')
    settle()
  }
  const [first, repeat] = game.runSummary().runs
  assert.equal(first.steals, 1)
  assert.equal(repeat.before?.rdKnownTop, undefined)
  assert.equal(repeat.before?.rdRetained, false)
  assert.equal(repeat.rd.firstPrint, first.rd.firstPrint)
  assert.equal(repeat.rd.knownTopRead, false)
})

test('A deeper card left after a steal becomes the next retained R&D top', () => {
  const { game, move, settle } = pair([], ['jailbreak'], ['offworld_office', 'hedge_fund'])
  move(a => a.kind === 'play' && a.id === 'jailbreak')
  move(a => a.mode === 'rd' || a.server === 'rd')
  settle()
  move(a => a.kind === 'run' && a.server === 'rd')
  settle()
  const [first, repeat] = game.runSummary().runs
  assert.equal(first.rd.firstPrint, 'offworld_office')
  assert.equal(first.rd.further, 1)
  assert.equal(repeat.before?.rdKnownTop, 'hedge_fund')
  assert.equal(repeat.rd.retainedTopRead, true)
})

test('Run audit keeps failed basic attempts separate and records only pre-run defenses', () => {
  const { game, move, settle } = pair([{
    id: 'remote1', ice: ['palisade'], root: [{ id: 'urtica_cipher', counters: { advancement: 2 } }],
  }])
  for (let i = 0; i < 2; i++) {
    move(a => a.kind === 'run' && a.server === 'remote1')
    settle()
  }
  const { runs, runnerTurns } = game.runSummary()
  assert.equal(runnerTurns, 1)
  assert.deepEqual(runs.map(r => r.before?.clicks), [4, 3])
  for (const run of runs) {
    assert.equal(run.kind, 'basic')
    assert.equal(run.outcome, 'ice')
    assert.equal(run.success, false)
    assert.equal(run.accesses, 0)
    assert.equal(run.before?.advancement, 2)
    assert.equal(run.before?.rezzed[0].id, 'palisade')
    assert.ok(!JSON.stringify(run).includes('urtica_cipher'))
  }
})

test('Run event pays after commitment and later access outcomes never become decision inputs', () => {
  const { game, move, settle } = pair([{ id: 'remote1', root: ['offworld_office'] }])
  move(a => a.kind === 'play' && a.id === 'overclock')
  move(a => a.server === 'remote1' || a.mode === 'remote1')
  settle()
  const { runs } = game.runSummary()
  assert.equal(runs.length, 1)
  const [r] = runs
  assert.equal(r.kind, 'event')
  assert.equal(r.source, 'overclock')
  assert.equal(r.before?.credits, 6)
  assert.equal(r.before?.clicks, 4)
  assert.equal(r.before?.grip, 2)
  assert.equal(r.success, true)
  assert.deepEqual([r.accesses, r.steals, r.stolenPoints, r.pointGain], [1, 1, 2, 2])
  assert.ok(!JSON.stringify(r.before).includes('offworld_office'))
})

test('A successful Archives run counts automatic accesses and does not count as a steal', () => {
  const { game, move, settle } = pair([])
  move(a => a.kind === 'run' && a.server === 'archives')
  settle()
  const [run] = game.runSummary().runs
  assert.equal(run.accesses, 2)
  assert.equal(run.steals, 0)
  assert.equal(run.success, true)
})

test('Flatline is a terminal observation, independent of whether the run succeeded', () => {
  const { game, move, settle } = pair([{ id: 'remote1', root: ['urtica_cipher'] }], ['sure_gamble'])
  move(a => a.kind === 'run' && a.server === 'remote1')
  settle()
  const [run] = game.runSummary().runs
  assert.equal(game.winCondition, 'flatline')
  assert.equal(run.success, true)
  assert.equal(run.flatline, true)
  assert.equal(run.accesses, 1)
  assert.equal(run.steals, 0)
  assert.ok(!JSON.stringify(run.before).includes('urtica_cipher'))
})
