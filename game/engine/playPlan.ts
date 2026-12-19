import type { Game, ModifierObserver, Piece } from './api.ts'
import { installReason } from './installPlan.ts'
import { msg } from './messages.ts'
import { def, sub, trashDiscount } from './pieces.ts'
import { needClicks, needPayment } from './requirements.ts'
import { addedCost, menuPrice } from './priceDetails.ts'

export const isEventOrOperation = (p: Piece) => p.card.type === 'operation' || p.card.type === 'event'

export function playAdjustment(g: Game, p: Piece, observe?: ModifierObserver) {
  const intrinsic = def(p).cost?.(g, p) ?? 0
  if (intrinsic) observe?.(p, intrinsic)
  return intrinsic + g.mod('playCost', p, undefined, observe)
}

export function extraClickPrice(g: Game, p: Piece) {
  const base = sub(p, 'double') ? 1 : sub(p, 'triple') ? 2 : (def(p).extraPlayClicks ?? 0)
  return menuPrice(g, p, base, observe => g.mod('playClicks', p, undefined, observe))
}

// A card effect can grant the play itself. Additional click costs apply
// even then, but the basic action's click only applies to direct plays.
export function playQuote(g: Game, p: Piece, baseClicks = 1) {
  const credits = menuPrice(g, p, p.card.cost ?? 0, observe => playAdjustment(g, p, observe))
  const time = extraClickPrice(g, p)
  return { clicks: baseClicks + time.cost, cost: credits.cost, price: def(p).variableCost ? null : credits.cost, credits, time }
}

export function playReason(g: Game, p: Piece, quote = playQuote(g, p, 0)) {
  const short = g.flags['cardClicks:' + p.uid] ? undefined : needClicks(quote.clicks, g[p.owner].clicks)
  if (short) return addedCost(undefined, quote.time.parts, short)
  if (p.owner === 'runner' && sub(p, 'current') && g.mod('noRunnerCurrent'))
    return msg('Cannot play current events.')
  const restriction = def(p).playRestriction?.(g, p)
  if (restriction) return restriction
  const payment = needPayment(g, p.owner, Math.max(0, quote.cost - (trashDiscount(g, p) ? 2 : 0)), 'play', p)
  if (payment) return addedCost(quote.credits.parts, undefined, payment)
}

export const playActionReason = (g: Game, p: Piece) => playReason(g, p, playQuote(g, p))

export function handReason(g: Game, p: Piece, quote?: ReturnType<typeof playQuote>) {
  return isEventOrOperation(p)
    ? playReason(g, p, quote ?? playQuote(g, p))
    : needClicks(1, g[p.owner].clicks) ?? installReason(g, p)
}
