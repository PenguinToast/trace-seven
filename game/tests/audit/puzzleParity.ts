import assert from 'node:assert/strict'
import { canBreak } from '../../engine/breakPlan.ts'
import { validPlaybackMove } from '../../engine/playbackMove.ts'
import type { BoardPlan } from '../../protocol.ts'
import { bundlePlan } from '../../puzzles/bundle.ts'
import { puzzleChoice, puzzleOptions } from '../../puzzles/moves.ts'
import { puzzleSelection } from '../../puzzles/recording.ts'
import { stableJSON } from '../../stableJSON.ts'
import type { MovePlan, View } from '../../types.ts'

// Every board button must have a unique portable address in the opponent
// menu and in the solver menu (which can include public engine modes).
let lastLargeMenu: string | undefined
export function checkPuzzleOptions(view: View, lookup: (key: string) => string | undefined) {
  // Every variant round-trip reconstructs the whole menu. Authenticate each
  // offered key once per projection. Broad menus (e.g. every subtype) can
  // recur unchanged hundreds of times when a saved decision is branched.
  const terms = new Map(view.actions.map(a => [a.key, lookup(a.key)]))
  const signature = view.actions.length > 32 ? JSON.stringify([view, [...terms]]) : undefined
  if (signature && signature === lastLargeMenu) return
  const modes = view.actions.some(a => terms.get(a.key) !== undefined)
    ? [undefined, (key: string) => terms.has(key) ? terms.get(key) : lookup(key)] : [undefined]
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
      // Match.apply sees only the expanded steps of a board shortcut.
      // Round-trip the original targets and payments from the seat's offer.
      if (mode || view.side !== 'runner') continue
      const shortcut = (plan: BoardPlan) => {
        const selected = puzzleSelection(view, action.key, plan, [{ key: action.key, move }])
        assert.ok(selected?.bundle)
        assert.deepEqual(bundlePlan(view, action, JSON.parse(stableJSON(selected.bundle)), options), plan)
      }
      for (const runServer of action.runTargets ?? []) shortcut({ runServer })
      for (const iceHost of action.iceHosts ?? []) shortcut({ iceHost })
      for (const host of action.rigHosts ?? []) shortcut({ rigHost: host.uid })
      if (action.gripPump && view.runner.hand.length) {
        shortcut({ gripBreak: { subs: [], cards: [view.runner.hand[0].uid] } })
        const q = action.gripBreak
        if (q) {
          const subs = q.eligible.slice(0, q.exact ?? 1)
          if (canBreak(q, subs)) shortcut({ gripBreak: {
            ice: q.ice, subs, cards: view.runner.hand.slice(0, q.cards).map(c => c.uid),
          } })
        }
      }
    }
  }
  if (signature) lastLargeMenu = signature
}

// Check against plans that the real engine accepted. This also catches a
// new plan field being silently dropped by the recorder.
export function checkPuzzlePlan(view: View, key: string, plan: MovePlan) {
  // Puzzles record individual priority passes. Private off-turn responses
  // are outside the acting seat's offer.
  if (plan.passOnApproach || plan.keepTurnPass || !view.actions.some(a => a.key === key)) return
  const options = puzzleOptions(view).map(o => ({ key: o.action.key, move: o.move }))
  const move = puzzleSelection(view, key, plan, options)
  if (plan.reverseGroups) {
    // Puzzle lines offer the original group labels. The recorder must
    // reject swapped labels instead of silently recording the other order.
    assert.equal(move, undefined)
    const original = options.find(o => o.key === key)!
    assert.equal(puzzleChoice(view, original.move, 'Rules audit').action.key, key)
    return
  }
  assert.ok(move)
  const restored = puzzleChoice(view, JSON.parse(stableJSON(move)), 'Rules audit')
  assert.equal(restored.action.key, key)
  assert.deepEqual(restored.plan, plan)
}
