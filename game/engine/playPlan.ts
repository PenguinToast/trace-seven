import type { Game, ModifierObserver, Piece } from './api.ts'
import { installReason } from './installPlan.ts'
import { msg } from './messages.ts'
import { def, sub, discountFunding } from './pieces.ts'
import { needClicks, needPayment } from './requirements.ts'
import { addedCost, menuPrice } from './priceDetails.ts'

export const isEventOrOperation = (p: Piece) => p.card.type === 'operation' || p.card.type === 'event'

export function playAdjustment(g: Game, p: Piece, observe?: ModifierObserver, waiveAdditional?: true) {
  const intrinsic = def(p).cost?.(g, p) ?? 0
  if (intrinsic) observe?.(p, intrinsic)
  return intrinsic + g.mod('playCost', p, undefined, observe)
    + (waiveAdditional ? 0 : g.mod('additionalPlayCost', p, undefined, observe))
}

export function extraClickPrice(g: Game, p: Piece) {
  const base = sub(p, 'double') ? 1 : sub(p, 'triple') ? 2 : (def(p).extraPlayClicks ?? 0)
  return menuPrice(g, p, base, observe => g.mod('playClicks', p, undefined, observe))
}

// A card effect can grant the play itself. Additional click costs apply
// even then, but the basic action's click only applies to direct plays.
export function playQuote(g: Game, p: Piece, baseClicks = 1) {
  const minimum = g.mod('additionalPlayCost', p)
  const credits = menuPrice(g, p, p.card.cost ?? 0, observe => playAdjustment(g, p, observe), 0, minimum)
  const time = extraClickPrice(g, p)
  return { minimum, clicks: baseClicks + time.cost, cost: credits.cost, price: def(p).variableCost ? null : credits.cost, credits, time }
}

export function playReason(g: Game, p: Piece, quote = playQuote(g, p, 0), waiveAdditional = false) {
  const short = waiveAdditional || g.flags['cardClicks:' + p.uid] ? undefined : needClicks(quote.clicks, g[p.owner].clicks)
  if (short) return addedCost(undefined, quote.time.parts, short)
  if (p.owner === 'runner' && sub(p, 'current') && g.mod('noRunnerCurrent'))
    return msg('Cannot play current events.')
  // CR 1.16.5a. Ignoring additional costs leaves any separate
  // play condition and the adjusted credit cost in place.
  const restriction = def(p).playRestriction?.(g, p)
    ?? (waiveAdditional ? undefined : def(p).payExtraRestriction?.(g, p))
  if (restriction) return restriction
  const cost = waiveAdditional ? Math.max(0, quote.cost - quote.minimum) : quote.cost
  const discountable = waiveAdditional ? cost : Math.max(0, cost - quote.minimum)
  const payment = needPayment(g, p.owner, Math.max(0, cost - discountFunding(g, p, discountable)), 'play', p)
  if (payment) return addedCost(quote.credits.parts, undefined, payment)
}

export const playActionReason = (g: Game, p: Piece) => playReason(g, p, playQuote(g, p))

export function handReason(g: Game, p: Piece, quote?: ReturnType<typeof playQuote>) {
  return isEventOrOperation(p)
    ? playReason(g, p, quote ?? playQuote(g, p))
    : needClicks(1, g[p.owner].clicks) ?? installReason(g, p)
}
