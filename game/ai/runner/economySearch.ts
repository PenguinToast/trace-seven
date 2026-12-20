import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { drawnContext, drawOffers } from '../dig.ts'
import { remainingDeck } from '../remaining.ts'
import { budget, resources } from '../resources.ts'
import { contingencies, search, type Budget } from '../search.ts'
import { plan, type Pick } from '../shared.ts'
import { availableDraws, grinderAction } from './grinder.ts'

function income(id: string) {
  const h = cardHints[id]
  return cards[id]?.type === 'event' && (h?.refill?.credits || h?.setCredits) &&
    !h.firstAction && !h.conditionalPlay && !h.optionalRun && !h.selfMeat && !h.selfCore
}

// Bank or draw for money. Only the first print of a random draw is
// priced. Other cards can absorb damage but never pay for a play.
export function economySearch(x: Context, best: Pick, options: Pick[]): Pick {
  const { v } = x, r = v.runner
  if (!x.hard || !x.opponent?.list || v.phase !== 'action' || v.run || v.active !== 'runner' ||
      r.credits > 4 || r.clicks < 2 || r.clicks > 4 || r.tags || r.deck <= r.handSize ||
      r.hand.length >= r.handSize || best.score > 7.1 || best.sequence || best.dig || best.prize ||
      best.coverage || best.objective || best.pressure ||
      (best.action.kind !== 'credit' && best.action.kind !== 'draw') ||
      grinderAction(x, best.action, '')) return best
  // Prefer an installed payout over speculative event income. Never
  // let a hypothetical continuation reverse a live safety veto.
  if (options.some(p => p.action.kind === 'ability' && cardHints[p.action.id!]?.economyAction)) return best
  const pool = remainingDeck(v)
  if (!pool) return best
  const outcomes = Object.keys(pool).filter(id => pool[id] && income(id))
    .sort((a, b) => pool[b] - pool[a] || a.localeCompare(b)).slice(0, 6)
    .map(observation => ({ observation, probability: pool[observation] / r.deck }))
  if (!outcomes.length) return best
  const safe = new Set(options.filter(p => p.score >= 0).map(p => p.action))
  const moves = resources<Budget>(x).filter(m => (!m.action || safe.has(m.action)) &&
    (m.label === 'credit' || income(m.label)))
  if (!moves.some(m => m.label === 'credit')) return best
  const value = (s: Budget) => s.clicks ? undefined : s.credits + 0.4 * Math.min(r.handSize, s.grip)
  const known = search(budget(x), moves, value, 64)
  if (!known) return best
  let pick = best, target = known.value + 0.15
  const limit = availableDraws(x)
  for (const offer of drawOffers(x, limit)) {
    if (offer.tutor || offer.followDraw || !safe.has(offer.action) || offer.clicks >= r.clicks ||
        offer.count > r.deck - r.handSize || offer.action.playWarningMessage) continue
    const after = budget(drawnContext(x, offer, []))
    // A held play unlocked by the draw provider has no original
    // offer. The only root action in this branch is the legal draw.
    const held = moves.filter(m => !m.source || m.source !== offer.action.card)
    const miss = search(after, held, value, 64, offer.action)
    if (!miss) continue
    const result = contingencies(outcomes, id => {
      const draw = { uid: '?income', id }
      const next = drawnContext(x, offer, [draw])
      const event = resources<Budget>(next).find(m => m.source === draw.uid)
      if (!event) return
      const hit = search(after, [...held, event], value, 64, offer.action)
      if (hit && hit.value > miss.value && hit.sources.includes(draw.uid))
        return { value: hit.value, choice: hit.path }
    }, miss.value)
    if (!result.branches.length || result.value <= target) continue
    target = result.value
    pick = { ...plan(best.score, 'Look for income or a missing icebreaker.'), action: offer.action,
      contingent: result.branches.map(({ observation, probability, choice }) =>
        ({ observation, probability, path: [offer.action.id ?? 'draw', ...choice] })) }
  }
  return pick
}
