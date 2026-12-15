import { validFundingPlan } from '../engine/fundingPlan.ts'
import { moveMessage, playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { parseStop, pauseForKey, pauseSettings, timingMode, toggleFunding } from '../engine/timing.ts'
import { jsonEncoder, stableJSON } from '../stableJSON.ts'
import type { Face, FundingPlan, MovePlan, View } from '../types.ts'
import { positionCopies } from './locations.ts'
import type { PuzzleBundle, PuzzleMove } from './types.ts'

export const withoutUIDs = jsonEncoder(key => key === 'uid')
export const withoutCopyIds = (record: PlaybackMove): PlaybackMove => JSON.parse(withoutUIDs(record))

// Pauses change which decisions the player will see. Record the desired
// state so editing an earlier step can't silently invert a toggle.
export function puzzlePause(view: View, key: string): PlaybackMove | undefined {
  const actor = view.side
  if (view.winner || view.decision !== actor) return
  if (key === 'cancel-order' && view.reaction?.queued?.length) return { kind: 'cancel-order', actor }
  const when = pauseForKey(key)
  if (when && (when !== 'program' || actor === 'runner'))
    return { kind: 'pause', actor, when, enabled: when === 'funding' ? toggleFunding(view).manualFunding : !view[pauseSettings[when].field] }
  const stop = parseStop(key, actor)
  if (stop && view.stops && !view.manualWindows && timingMode(view, stop.name) !== stop.mode)
    return { kind: 'timing', actor, window: stop.name, policy: stop.mode }
}

export function puzzlePayment(view: View, key: string, fundingPlan: FundingPlan) {
  const action = view.actions.find(a => a.key === key)
  if (!view.funding || !validFundingPlan(view.funding, fundingPlan) || !action || action.mode !== fundingPlan[0]?.amount) return
  const plan: MovePlan = { fundingPlan }
  const record = playedMove(view, key, plan)
  return { action, plan, record, move: withoutCopyIds(record) }
}

// A complete split can share its first payment key with many different
// allocations. Identify the whole choice when offering or editing a reply.
export function replyOption(move: PuzzleMove, record: PlaybackMove = move) {
  return { key: stableJSON(move), move, caption: moveMessage(record) }
}

type Choice = { key: string; move: PuzzleMove }

// Attach the board selection to the exact button in the current offer.
// Both the solver and the opponent use this path.
export function puzzleSelection(view: View, key: string, plan: MovePlan, options: Choice[]): PuzzleMove | undefined {
  if (plan.fundingPlan) return puzzlePayment(view, key, plan.fundingPlan)?.move
  const first = options.find(o => o.key === key)
  if (!first) return
  const bundle = puzzleBundle(view, plan, options)
  return bundle && { ...first.move, bundle }
}

// Never store a wire key or a game-specific UID in an authored selection.
function puzzleBundle(view: View, plan: MovePlan, options: Choice[]): PuzzleBundle | undefined {
  if (plan.orderKeys || plan.pickKeys) {
    const choices = new Map(options.map(o => [o.key, o.move]))
    const moves = (plan.orderKeys ?? plan.pickKeys!).map(k => choices.get(k))
    if (!moves.every(m => m !== undefined) || moves.some(m => m.bundle || m.resumeTiming)) return
    return plan.orderKeys ? { orderKeys: moves } : { pickKeys: moves }
  }
  if (plan.reviewPrograms === true) return { reviewPrograms: true }
  const copies = new Map(Array.from(positionCopies<Face>(view, c => c.hosted), ([slot, c]) =>
    [c.uid, c.id ? { slot, id: c.id } : undefined]))
  if (plan.reviewPrograms) {
    const target = copies.get(plan.reviewPrograms)
    return target && { reviewPrograms: target }
  }
  if (plan.breakPlan) {
    const ice = copies.get(plan.breakPlan.ice)
    return ice && { breakPlan: { ice, subs: plan.breakPlan.subs } }
  }
  const selected = (plan.discards ?? plan.trashInstalled)?.map(uid => copies.get(uid))
  if (!selected || !selected.every(c => c !== undefined)) return
  return plan.discards ? { discards: selected } : { trashInstalled: selected }
}
