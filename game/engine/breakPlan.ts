import { validOpaqueId, type BreakQuote, type CounterCost, type Face, type RowId } from '../types.ts'

// A grant can introduce another copy of a printed instruction. Never match
// by wording, source or ordinal when an encounter supplies row identities.
export function rowIds(rows: Face['subs']): RowId[] | undefined {
  if (!rows?.length) return
  const ids = rows.map(row => row.rowId)
  if (ids.every(validOpaqueId) && new Set(ids).size === ids.length) return ids
}

// Compare two sightings of the same encounter, including a resolution
// captured before the final board was projected.
export function rowSlots(layout: readonly RowId[], rows: readonly RowId[]) {
  const slots = new Map(layout.map((id, i) => [id, i]))
  return rows.map(id => slots.get(id) ?? null)
}

type Cost = { credits: number; clicks: number; counterBoost?: CounterCost; breakCounter?: CounterCost }

export function breakCost(quote: BreakQuote, count: number): Cost {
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
