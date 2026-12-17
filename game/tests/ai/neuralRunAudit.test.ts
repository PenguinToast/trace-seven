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
function pair(servers: Puzzle['servers'], hand = ['overclock', 'sure_gamble']) {
  const base = findPuzzle('pressure-test')!
  const puzzle: Puzzle = {
    ...base, clicks: 4, rig: [], servers, runner: { ...base.runner, credits: 6, hand },
    corp: { ...base.corp, credits: 0, discard: ['hedge_fund', 'sprint'] },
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
      move(a => a.kind === 'continue' || a.access === 'steal' || a.access === 'leave')
    }
  }
  return { game, move, settle }
}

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
