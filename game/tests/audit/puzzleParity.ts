import assert from 'node:assert/strict'
import { validPlaybackMove } from '../../engine/playbackMove.ts'
import { puzzleChoice, puzzleOptions } from '../../puzzles/moves.ts'
import { puzzleSelection } from '../../puzzles/recording.ts'
import { stableJSON } from '../../stableJSON.ts'
import type { MovePlan, View } from '../../types.ts'

// Every board button must have a unique portable address in the opponent
// menu and in the solver menu (which can include public engine modes).
export function checkPuzzleOptions(view: View, lookup: (key: string) => string | undefined) {
  const modes = view.actions.some(a => lookup(a.key) !== undefined) ? [undefined, lookup] : [undefined]
  for (const mode of modes) {
    const seen = new Set<string>()
    const options = puzzleOptions(view, mode)
    assert.equal(options.length, view.actions.length)
    for (const { action, move } of options) {
      const json = stableJSON(move)
      const { variant, ...fact } = move
      assert.ok(validPlaybackMove(fact), 'Invalid puzzle move: ' + json)
      assert.ok(!seen.has(json), 'Ambiguous puzzle move: ' + json)
      seen.add(json)
      if (variant) assert.equal(puzzleChoice(view, JSON.parse(json), 'Rules audit', mode).action.key, action.key)
    }
  }
}

// Check against plans that the real engine accepted. This also catches a
// new plan field being silently dropped by the recorder.
export function checkPuzzlePlan(view: View, key: string, plan: MovePlan) {
  // Puzzles record individual priority passes. Private off-turn responses
  // are outside the acting seat's offer.
  if (plan.passOnApproach || plan.keepTurnPass || !view.actions.some(a => a.key === key)) return
  const options = puzzleOptions(view).map(o => ({ key: o.action.key, move: o.move }))
  const move = puzzleSelection(view, key, plan, options)
  assert.ok(move)
  const restored = puzzleChoice(view, JSON.parse(stableJSON(move)), 'Rules audit')
  assert.equal(restored.action.key, key)
  assert.deepEqual(restored.plan, plan)
}
