import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { puzzles } from '../../puzzles/index.ts'
import { checkPuzzles } from '../../server/puzzleValidation.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'

test('Every demonstration plays legal moves to a win and only shows the solving seat', () => {
  assert.equal(new Set(puzzles.map(p => p.id)).size, puzzles.length)
  for (const p of puzzles) {
    checkPuzzles([p])
    const tape = puzzleSolution(p)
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
