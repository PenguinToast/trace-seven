import type { Action, TraceBid } from '../../types.ts'

type Spend = Action & { mode: number }
export const isTraceSpend = (a: Action): a is Spend =>
  a.kind === 'choice' && typeof a.mode === 'number'

// The menu accounts for spend restrictions and alternate credit sources.
// Its order and wire keys need not correspond to the amounts.
export function traceOffers(bid: TraceBid, actions: Action[]) {
  const spends = actions.filter(isTraceSpend).sort((a, b) => a.mode - b.mode)
  const needed = Math.max(0, bid.base + (bid.corp ?? 0) - bid.link)
  const match = bid.corp === undefined ? undefined : spends.find(a => a.mode === needed)
  const zero = spends.find(a => a.mode === 0)
  return { spends, needed, match, zero }
}
