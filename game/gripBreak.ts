import { canBreak } from './engine/breakPlan.ts'
import type { BoardPlan } from './protocol.ts'
import type { Action, View } from './types.ts'

export function gripBreakProblem(view: View, first: Action | undefined, { ice, subs, cards }: NonNullable<BoardPlan['gripBreak']>) {
  const hand = view.runner.hand
  if (!first?.gripPump || !cards.length || cards.length > hand.length || new Set(cards).size !== cards.length ||
      !cards.every(uid => hand.some(p => p.uid === uid))) return 'Invalid card selection'
  if (!subs.length) return ice === undefined && cards.length === 1 ? undefined : 'Invalid card selection'
  const quote = first.gripBreak
  if (view.window !== 'encounter-ice' || !ice || view.run?.ice !== ice || quote?.ice !== ice ||
      !quote.breakCounter || quote.cards !== cards.length || !canBreak(quote, subs) ||
      !subs.every((n, i) => !i || n > subs[i - 1])) return 'Invalid selection of subroutines'
}
