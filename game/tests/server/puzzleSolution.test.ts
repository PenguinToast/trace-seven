import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import { playbackTape, restorePlayback } from '../../engine/playback.ts'
import { puzzles } from '../../puzzles/index.ts'
import { checkPuzzles } from '../../server/puzzleValidation.ts'
import { puzzleSolution } from '../../server/puzzleSolution.ts'
import { puzzleChoice } from '../../server/puzzleMoves.ts'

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
