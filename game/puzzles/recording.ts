import { validFundingPlan } from '../engine/fundingPlan.ts'
import { moveMessage, playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { parseStop, pauseForKey, pauseSettings, timingMode, toggleFunding } from '../engine/timing.ts'
import { jsonEncoder, stableJSON } from '../stableJSON.ts'
import type { FundingPlan, MovePlan, View } from '../types.ts'

export const withoutUIDs = jsonEncoder(key => key === 'uid')
export const withoutCopyIds = (record: PlaybackMove): PlaybackMove => JSON.parse(withoutUIDs(record))

// Pauses change which decisions the player will see. Record the desired
// state so editing an earlier step can't silently invert a toggle.
export function puzzlePause(view: View, key: string): PlaybackMove | undefined {
  const actor = view.side
  if (view.winner || view.decision !== actor) return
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
export function replyOption(move: PlaybackMove) {
  return { key: stableJSON(move), move, caption: moveMessage(move) }
}
