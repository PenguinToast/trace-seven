import { sameJSON } from '../../engine/playbackDelta.ts'
import type { Snapshot } from '../../protocol.ts'
import type { Action, View } from '../../types.ts'
import { quickAbility } from './cardIntent.ts'

// Keys belong to a single decision. Match the copy, mode and complete
// public quote, then use only the replacement decision's own key.
export function sameOffer(a: Action, b: Action) {
  return a === b || (a.kind === b.kind && a.card === b.card && sameJSON({ ...a, key: b.key }, b))
}

export function canBuffer(v: View, a: Action) {
  return v.phase === 'action' && v.decision === v.side && v.active === v.side &&
    (a.kind === 'credit' || (a.singleClick && quickAbility(v, a)?.repeat))
}

export function nextRepeat(from: Snapshot, action: Action, to: Snapshot) {
  const { view: v, brief: b } = to
  if (!to.undo || to.rewind || b.id !== from.brief.id || b.branch !== from.brief.branch ||
      b.revision !== from.brief.revision + 1 || to.step !== b.revision || to.lastDecisionBy !== v.side ||
      v.side !== from.view.side || v.turn !== from.view.turn || v[v.side].clicks !== from.view[v.side].clicks - 1)
    return
  const next = v.actions.find(a => sameOffer(action, a))
  return next && canBuffer(v, next) ? next : undefined
}
