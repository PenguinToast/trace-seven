import assert from 'node:assert/strict'
import test from 'node:test'
import { MilestoneMatch } from '../../bench/neural/milestones.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'

function opening(side: 'corp' | 'runner') {
  const base = findPuzzle('pressure-test')!
  const puzzle: Puzzle = {
    ...base, side, active: side, clicks: 4, rig: [],
    servers: [
      { id: 'remote1', root: [{ id: 'offworld_office', counters: { advancement: 3 } }] },
      { id: 'remote2', root: ['offworld_office'], ice: ['palisade'] },
    ],
    corp: { ...base.corp, credits: 4, hand: [], discard: ['hedge_fund', 'sprint'] },
    runner: { ...base.runner, credits: 6, hand: ['sure_gamble'] },
  }
  const { corp, runner } = puzzleDecks(puzzle)
  const game = new MilestoneMatch('milestones', corp, runner, undefined, puzzle)
  const prompts = { corp: 0, runner: 0 }
  function move(choose: (a: Action) => boolean) {
    assert.equal(game.outcomes(), undefined)
    const seat = game.actingSeat, v = game.project(seat)
    const action = v.actions.find(choose)
    assert.ok(action, JSON.stringify(v.actions))
    game.selected(seat, action, v.actions.length > 1, v.phase === 'action' && !v.run)
    game.apply(seat, action.key)
    return prompts[seat]++
  }
  return { game, move }
}

test('Only the selected physical agenda receives score credit, with a deadline', () => {
  const { game, move } = opening('corp')
  const [a, b] = game.servers.slice(-2).map(s => s.root[0])
  // Record an earlier attempt on the same physical copy outside the horizon.
  const advance = (uid: string) => game.project('corp').actions.find(o => o.kind === 'advance' && o.card === uid)!
  game.selected('corp', advance(a.uid), true, true)
  game.turn += 2
  const other = move(o => o.kind === 'advance' && o.card === b.uid)
  const scored = move(o => o.kind === 'advance' && o.card === a.uid)
  move(o => o.kind === 'score')
  assert.ok(game.corp.scored.includes(a))
  game.winner ??= 'corp'
  assert.deepEqual(game.outcomes(), { corp: [[0, 0, 0], [other + 1, 0, 0], [scored + 1, 1, 0]], runner: [] })
})

test('Basic run targets distinguish ice stops, automatic accesses and steals on different attempts', () => {
  const { game, move } = opening('runner')
  function run(server: string) {
    const index = move(o => o.kind === 'run' && o.server === server)
    for (let i = 0; i < 20 && game.run && !game.winner; i++)
      move(o => o.kind === 'continue' || o.access === 'steal' || o.access === 'leave')
    assert.ok(!game.run || game.winner)
    return index
  }
  const blocked = run('remote2'), archives = run('archives'), steal = run('remote1')
  assert.ok(game.runner.scored.some(p => p.id === 'offworld_office'))
  game.winner ??= 'runner'
  assert.deepEqual(game.outcomes(), { corp: [], runner: [[blocked, 0, 0], [archives, 1, 0], [steal, 1, 1]] })
})
