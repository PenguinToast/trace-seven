import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleChoice } from '../../server/puzzleMoves.ts'
import { decline, move, start, yes } from './play.ts'

test('After Hours punishes an exposed agenda and a missed rez', () => {
  const p = findPuzzle('after-hours')!
  for (const server of ['new', 'remote1']) {
    const g = start(p)
    for (const step of p.moves) {
      if (step.kind === 'install') break
      const { action } = puzzleChoice(g.project('corp'), step, p.id)
      move(g, a => a.key === action.key)
    }
    move(g, a => a.server === server)
    while (g.active === 'runner' && !g.winner) move(g, 'continue')
    assert.deepEqual(g.runner.scored.map(f => f.id), ['vulnerability_audit'])
  }
})

test('Demolition Contract can end in a Corp win before the Runner gets a second turn', () => {
  const g = start(findPuzzle('demolition-contract')!)
  move(g, 'credit')
  move(g, 'end-turn')
  assert.equal(g.winner, 'corp')
  assert.equal(g.winCondition, 'superdeep_borehole')
})

test('Eviction Notice needs more damage than the remaining grip at the start of the final Corp turn', () => {
  for (const fourthCounter of [false, true]) {
    const g = start(findPuzzle('eviction-notice')!)
    move(g, 'advance', 'clearinghouse')
    move(g, 'rez', 'dr_vientiane_keeling')
    move(g, 'end-turn')
    move(g, /Clearinghouse/)
    move(g, decline)
    move(g, 'play', 'seamless_launch')
    move(g, /Clearinghouse/)
    move(g, 'credit')
    if (fourthCounter) move(g, 'advance', 'clearinghouse')
    else move(g, 'credit')
    move(g, 'end-turn')
    assert.equal(g.runner.hand.length, 3)
    move(g, /Clearinghouse/)
    move(g, yes)
    if (!fourthCounter) {
      assert.equal(g.runner.hand.length, 0)
      for (let i = 0; i < 3; i++) move(g, 'credit')
      move(g, 'end-turn')
    }
    assert.equal(g.winner, fourthCounter ? 'corp' : 'runner')
    assert.equal(g.winCondition, fourthCounter ? 'flatline' : 'turnEnded')
  }
})
