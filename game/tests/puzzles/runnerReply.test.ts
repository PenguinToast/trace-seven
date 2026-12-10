import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { decline, leave, move, start, steal } from './play.ts'

test('Branch Office punishes trading Fermenter under Cordon and cashing it out under NEXT', () => {
  const p = findPuzzle('branch-office')!
  for (const cordon of [true, false]) {
    const replies = cordon ? p.replies : p.alternatives![0].replies
    const g = start({ ...p, replies })
    move(g, 'run', undefined, 'archives')
    move(g, 'continue')
    move(g, 'choice', 'world_tree')
    move(g, 'select', 'unity')
    move(g, 'select', 'fermenter')
    move(g, 'end-turn')
    move(g, 'run', undefined, 'archives')
    move(g, 'continue')
    if (cordon) {
      move(g, 'choice', 'world_tree')
      move(g, 'select', 'fermenter')
      move(g, 'select', 'cleaver')
      move(g, 'credit')
      move(g, 'credit')
      move(g, 'run', undefined, 'remote1')
      move(g, 'dynamic-ability', 'endurance')
      move(g, 'continue')
      assert.equal(g.runner.credits, 5)
      assert.equal(g.project('runner').actions.some(steal), false)
      move(g, leave)
    } else {
      move(g, 'choice', 'endurance')
      move(g, decline)
      move(g, 'ability', 'fermenter')
      move(g, 'credit')
      move(g, 'run', undefined, 'remote1')
      assert.equal(g.runner.credits, 8)
      assert.equal(g.project('runner').actions.some(a => a.id === 'endurance'), false)
      move(g, 'continue')
    }
    move(g, 'end-turn')
    assert.equal(g.winner, 'corp')
    assert.equal(g.winCondition, 'turnEnded')
  }
})
