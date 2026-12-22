import type { BreakQuote, CounterCost } from '../types.ts'
import { nativeBreakers } from './native.ts'
import { nativeCost, nativeSelection } from './nativeBreakers.ts'

type Cost = { credits: number; clicks: number; counterBoost?: CounterCost; breakCounter?: CounterCost }

export function breakCost(quote: BreakQuote, count: number): Cost {
  if (nativeBreakers) return nativeCost(quote, count)
  const batches = Math.ceil(count / quote.per)
  return {
    credits: count ? quote.boost + quote.price * batches : 0,
    clicks: (quote.clicks ?? 0) * batches,
    ...(count && quote.counterBoost && { counterBoost: quote.counterBoost }),
    ...(count && quote.breakCounter && {
      breakCounter: { type: quote.breakCounter.type, count: quote.breakCounter.count * batches },
    }),
  }
}

export function canBreak(quote: BreakQuote, subs: number[], picking = false, ordered = false) {
  if (nativeBreakers) return nativeSelection(quote, subs, picking, ordered)
  return (
    subs.length > 0 && subs.length <= quote.max &&
    (quote.exact === undefined || quote.exact === subs.length) &&
    (!quote.fixedBatch || picking || subs.length === quote.max || subs.length % quote.per === 0) &&
    (ordered ? subs.every((i, j) => !j || i > subs[j - 1]) : new Set(subs).size === subs.length) &&
    subs.every((i) => quote.eligible.includes(i)) &&
    (quote.nativeLimit === undefined ||
      subs.filter((i) => quote.native!.includes(i)).length <= quote.nativeLimit)
  )
}
