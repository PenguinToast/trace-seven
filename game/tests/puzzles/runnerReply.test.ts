import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { decline, leave, move, start, steal } from './play.ts'

function tradeUnity(program: 'fermenter' | 'cleaver', tieBreak: number) {
  const p = findPuzzle('branch-office')!
  const g = start(p, false, tieBreak)
  move(g, 'run', undefined, 'rd')
  move(g, 'continue')
  move(g, 'choice', 'world_tree')
  move(g, 'select', 'unity')
  move(g, 'select', program)
  move(g, leave)
  move(g, 'end-turn')
  return g
}

test('In Branch Office an early Cleaver draws Cordon even when NEXT would win a tie', () => {
  const g = tradeUnity('cleaver', 1)
  assert.ok(g.corp.other.some(c => c.id === 'napd_cordon'))
  move(g, 'run', undefined, 'archives')
  move(g, 'continue')
  move(g, 'choice', 'world_tree')
  move(g, 'select', 'cleaver')
  move(g, 'select', 'fermenter')
  move(g, 'ability', 'fermenter')
  move(g, 'credit')
  move(g, 'run', undefined, 'remote1')
  move(g, 'dynamic-ability', 'endurance')
  move(g, 'continue')
  assert.equal(g.runner.credits, 6)
  assert.equal(g.project('runner').actions.some(steal), false)
  move(g, leave)
  move(g, 'end-turn')
  assert.equal(g.winner, 'corp')
})

test('Branch Office punishes trading Fermenter under Cordon and cashing it out under NEXT', () => {
  for (const cordon of [true, false]) {
    const g = tradeUnity('fermenter', cordon ? 0 : 1)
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
