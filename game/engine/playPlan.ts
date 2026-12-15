import type { Game, Piece } from './api.ts'
import { installReason } from './installPlan.ts'
import { def } from './pieces.ts'
import { needClicks, needCredits } from './requirements.ts'

export const isEventOrOperation = (p: Piece) => p.card.type === 'operation' || p.card.type === 'event'

// A card effect can grant the play itself. Additional click costs apply
// even then, but the basic action's click only applies to direct plays.
export function playQuote(g: Game, p: Piece, baseClicks = 1) {
  const cost = g.playCost(p)
  return { clicks: baseClicks + g.extraClicks(p), cost, price: def(p).variableCost ? null : cost }
}

export function playReason(g: Game, p: Piece, quote = playQuote(g, p, 0)) {
  return needClicks(quote.clicks, g[p.owner].clicks)
    ?? def(p).playRestriction?.(g, p)
    ?? needCredits(quote.cost, g.money(p.owner, 'play', p))
}

export const playActionReason = (g: Game, p: Piece) => playReason(g, p, playQuote(g, p))

export function handReason(g: Game, p: Piece, quote?: ReturnType<typeof playQuote>) {
  return isEventOrOperation(p)
    ? playReason(g, p, quote ?? playQuote(g, p))
    : needClicks(1, g[p.owner].clicks) ?? installReason(g, p)
}
