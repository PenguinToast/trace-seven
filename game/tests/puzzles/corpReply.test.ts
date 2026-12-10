import assert from 'node:assert/strict'
import test from 'node:test'
import { findPuzzle } from '../../puzzles/index.ts'
import { decline, move, start } from './play.ts'

test('In Match Point each breaker steals the final two points against the other plan’s defense', () => {
  const p = findPuzzle('match-point')!
  const breakers = []
  for (const line of [p, ...p.alternatives!]) {
    const g = start({ ...p, replies: line.replies })
    move(g, 'play', 'key_performance_indicators')
    move(g, a => a.mode === 'install-ice-for-free')
    move(g, a => a.server === 'remote1')
    move(g, decline)
    move(g, a => a.mode === 'place-1-advancement-counter')
    move(g, 'select', 'lightning_laboratory')
    move(g, 'end-turn')
    const breaker = g.rig[0].id
    breakers.push(breaker)
    if (breaker === 'cleaver') {
      move(g, 'rez', 'akhet')
      move(g, 'continue')
    } else {
      move(g, 'continue')
      move(g, 'rez', 'flyswatter')
    }
    move(g, 'continue')
    assert.equal(g.runner.scored.at(-1)?.id, 'lightning_laboratory')
    assert.equal(g.winner, 'runner')
  }
  assert.deepEqual(breakers.sort(), ['cleaver', 'unity'])
})
