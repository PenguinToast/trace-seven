import type { Definition, Game, Piece } from './api.ts'
import type { Side } from '../types.ts'
import { joinMessages, msg, type Message } from './messages.ts'

// Names are public log references, including the printing in effect
// when a lasting restriction was created. Keep the rule text separate.
export function namedReason(reason: Message, names: Message[]) {
  return names.length ? joinMessages([joinMessages(names, ' + '), reason], '\n') : reason
}

export function sourcedReason(g: Game, reason: Message, sources: Piece | Piece[], target?: Piece) {
  return namedReason(reason, g.attribution(target, sources))
}

// A failed requirement doubles as the private, translatable explanation.
// Callers pass the spendable amount for the actual purpose and target.
export function needCredits(cost: number, available: number) {
  if (cost > available) return msg('Requires {0}. You have {1} available.', msg('{0}₡', cost), msg('{0}₡', available))
}

export function poolRestriction(g: Game, side: Side, purpose: string) {
  if (purpose === 'stealth') return 'stealth'
  if (side === 'runner' && g.flags.freezePool) return 'locked'
}

// Explain unavailable funds only after the actual payment check fails.
export function needPayment(g: Game, side: Side, cost: number, purpose = '', target?: Piece) {
  const reason = needCredits(cost, g.money(side, purpose, target))
  if (!reason) return
  if (side === 'runner' && g.spendingBlocker)
    return sourcedReason(g, reason, g.spendingBlocker, target)
  if (poolRestriction(g, side, purpose) === 'locked' && g.runner.credits && g.run?.source)
    return sourcedReason(g, joinMessages([msg('Credit pool locked'), reason], '\n'), g.run.source, target)
  return reason
}

export function needClicks(cost: number, available: number) {
  if (cost > available) return msg('Requires {0}. You have {1} available.', msg('{0}[click]', cost), msg('{0}[click]', available))
}

type TagState = { runner: { tags?: number }; mod?: (key: string) => number }
// A constant ability can add tags without creating removable counters.
export const tagCount = (g: TagState) => (g.runner.tags ?? 0) + (g.mod?.('additionalTags') ?? 0)
export const needRemovableTag = (g: TagState) =>
  g.runner.tags ? undefined : isTagged(g) ? msg('Remove 1 tag') : msg('The Runner must be tagged.')
export const isTagged = (g: TagState) => (g.runner.tags ?? 0) > 0 || !!g.mod?.('additionalTags') || !!g.mod?.('alwaysTagged')
export const needUntagged = (g: TagState) => isTagged(g) ? msg('The Runner must be untagged.') : undefined
export const iceBreakRestriction = (g: TagState, rule: Definition['iceBreakRestriction']) =>
  rule === 'untagged' ? needUntagged(g) : undefined

export function actionTiming(phase: string) {
  if (phase !== 'action' && phase !== 'action-only') return msg('Only as an action on your turn.')
}

export const needPriority = msg('Requires priority in a paid ability window.')

export function paidTiming(phase: string) {
  if (phase === 'closed' || phase === 'action-only') return needPriority
}

// CR 1.16.1b. A mandatory interruption makes damage unpayable as a cost.
// Optional prevention does not interfere with payment.
export function preventsDamageCost(g: Game, type: 'net' | 'core') {
  return !!g.runner.identity.marks.preventDamage || !!g.mod('preventDamageCost') ||
    (type === 'net' && !!g.mod('preventNetDamageCost'))
}
