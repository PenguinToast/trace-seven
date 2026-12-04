import assert from 'node:assert/strict'
import test from 'node:test'
import { puzzles } from '../../puzzles/index.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'

test('Every demonstration plays legal moves to a win and only shows the solving seat', () => {
  for (const p of puzzles) {
    const tape = puzzleSolution(p.id)
    assert.equal(tape.views[0].winner, undefined, p.id)
    assert.equal(tape.views.at(-1)?.winner, p.side, p.id)
    assert.equal(tape.decisions.length, tape.views.length)
    for (const [i, v] of tape.views.entries()) {
      assert.equal(v.side, p.side)
      if (v.decision && v.decision !== p.side && !v.winner) {
        assert.equal(tape.decisions[i + 1], v.decision + ' decision')
        assert.deepEqual(v.actions, [])
      }
    }
  }
})
