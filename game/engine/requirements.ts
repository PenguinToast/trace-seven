import { msg } from './messages.ts'

// A failed requirement doubles as the private, translatable explanation.
// Callers pass the spendable amount for the actual purpose and target.
export function needCredits(cost: number, available: number) {
  if (cost > available) return msg('Requires {0}. You have {1} available.', msg('{0}₡', cost), msg('{0}₡', available))
}

export function needClicks(cost: number, available: number) {
  if (cost > available) return msg('Requires {0}. You have {1} available.', msg('{0}[click]', cost), msg('{0}[click]', available))
}

export function actionTiming(phase: string) {
  if (phase !== 'action' && phase !== 'action-only') return msg('Only as an action on your turn.')
}

export function paidTiming(phase: string) {
  if (phase === 'closed' || phase === 'action-only') return msg('Requires priority in a paid ability window.')
}
