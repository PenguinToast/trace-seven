import type { CardHints } from '../engine/cardHints.ts'
import { cardHints } from '../registry.ts'
import type { Server } from '../types.ts'
import type { Context } from './context.ts'

// Loss is limited by the pool. An empty pool can pay this toll for
// free. Save the last click for clearing a tag if credits permit it.
export function clickToll(x: Context, tax: NonNullable<CardHints['serverTax']>, credits: number, clicks: number) {
  const loss = Math.min(credits, tax.lose ?? 0), spend = tax.orClick ?? 0
  const clear = (x.v.runner.tags ?? 0) >= clicks && credits - loss >= 2
  return spend > 0 && clicks >= spend && loss > spend && !clear
    ? { clicks: spend, credits: 0 } : { clicks: 0, credits: loss }
}

// Price repeated marks against the same remaining resources that the
// actual sequence of run-start choices will have available.
export function serverChoiceCost(x: Context, s: Server, credits: number, clicks: number) {
  const total = { credits: 0, clicks: 0 }
  for (const target of x.v.choices ?? []) {
    if (target.server !== s.id) continue
    const tax = cardHints[target.id]?.serverTax
    if (!tax?.orClick || !x.v.corp.scored.some(f => f.uid === target.source && !f.suppressed)) continue
    const toll = clickToll(x, tax, credits - total.credits, clicks - total.clicks)
    total.credits += toll.credits
    total.clicks += toll.clicks
  }
  return total
}
