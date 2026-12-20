import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import { counters } from '../shared.ts'

// Most actions have a fixed yield. Some convert part of their payout
// to draws, with the split changing after every activation.
export function projectedPayout(f?: Face) {
  const income = cardHints[f?.id ?? '']?.economyAction
  if (!income?.drawPerPower) return income
  const draw = counters(f, 'power')
  return { ...income, credits: income.credits - draw, draw }
}
