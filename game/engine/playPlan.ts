import type { Game, Piece } from './api.ts'
import { installReason } from './installPlan.ts'
import { def } from './pieces.ts'
import { needClicks, needCredits } from './requirements.ts'

export const isEventOrOperation = (p: Piece) => p.card.type === 'operation' || p.card.type === 'event'

// A card effect can grant the play itself. Additional click costs apply
// even then, but the basic action's click only applies to direct plays.
export function playReason(g: Game, p: Piece, baseClicks = 0) {
  return needClicks(baseClicks + g.extraClicks(p), g[p.owner].clicks)
    ?? def(p).playRestriction?.(g, p)
    ?? needCredits(g.playCost(p), g.money(p.owner, 'play', p))
}

export const playActionReason = (g: Game, p: Piece) => playReason(g, p, 1)

export function handReason(g: Game, p: Piece) {
  return isEventOrOperation(p)
    ? playActionReason(g, p)
    : needClicks(1, g[p.owner].clicks) ?? installReason(g, p)
}
