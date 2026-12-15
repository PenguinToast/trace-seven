import type { Game, Piece } from './api.ts'
import { installReason } from './installPlan.ts'
import { def } from './pieces.ts'
import { needClicks, needPayment, sourcedReason } from './requirements.ts'
import { menuPrice } from './priceDetails.ts'

export const isEventOrOperation = (p: Piece) => p.card.type === 'operation' || p.card.type === 'event'

// A card effect can grant the play itself. Additional click costs apply
// even then, but the basic action's click only applies to direct plays.
export function playQuote(g: Game, p: Piece, baseClicks = 1) {
  const credits = menuPrice(p, observe => g.playCost(p, observe))
  const time = menuPrice(p, observe => g.extraClicks(p, observe))
  return { clicks: baseClicks + time.cost, cost: credits.cost, price: def(p).variableCost ? null : credits.cost, credits, time }
}

export function playReason(g: Game, p: Piece, quote = playQuote(g, p, 0)) {
  const short = needClicks(quote.clicks, g[p.owner].clicks)
  if (short) return quote.time.added ? sourcedReason(g, short, quote.time.sources!) : short
  return def(p).playRestriction?.(g, p) ?? needPayment(g, p.owner, quote.cost, 'play', p, quote.credits.sources)
}

export const playActionReason = (g: Game, p: Piece) => playReason(g, p, playQuote(g, p))

export function handReason(g: Game, p: Piece, quote?: ReturnType<typeof playQuote>) {
  return isEventOrOperation(p)
    ? playReason(g, p, quote ?? playQuote(g, p))
    : needClicks(1, g[p.owner].clicks) ?? installReason(g, p)
}
