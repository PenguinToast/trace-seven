import type { BreakQuote } from '../types.ts'

export function breakCost(quote: BreakQuote, count: number) {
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

export function canBreak(quote: BreakQuote, subs: number[], picking = false) {
  return (
    subs.length > 0 && subs.length <= quote.max &&
    (quote.exact === undefined || quote.exact === subs.length) &&
    (!quote.fixedBatch || picking || subs.length === quote.max || subs.length % quote.per === 0) &&
    new Set(subs).size === subs.length &&
    subs.every((i) => quote.eligible.includes(i)) &&
    (quote.nativeLimit === undefined ||
      subs.filter((i) => quote.native!.includes(i)).length <= quote.nativeLimit)
  )
}
