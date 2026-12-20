import { duringRun, type Abilities, type OfferAbility, type Game, type Piece, type PrintedAction } from './api.ts'
import { counter } from './logMessages.ts'
import { msg, type Message } from './messages.ts'
import { actionTiming, needClicks, paidTiming } from './requirements.ts'
import { usedThisTurn } from './turnLimits.ts'
import type { ActionTerms } from './actionTerms.ts'
import type { Side, UnavailableAction } from '../types.ts'

export type Requirement = (g: Game, p: Piece, side: Side, phase: string) => Message | undefined
type Display =
  | { terms: ActionTerms; publicTerms?: never }
  | { publicTerms: (g: Game, p: Piece, phase: string) => ActionTerms; terms?: never }
type Activation = PrintedAction & Display & {
  clicks?: number
  kind?: UnavailableAction['kind']
  printed?: (g: Game, p: Piece, side: Side) => boolean
  need?: Requirement
  // For a matching break interface, strength and payment can change as
  // the Runner uses other abilities. Check target and timing first.
  breakCost?: Requirement
  // Some combined modes can still boost when they cannot break. Their
  // target limits apply only to the encounter label, not the activation.
  breakTarget?: Requirement
}

// A missing ability (other face, other player) has no explanation.
// For a printed ability the same first failing requirement gates the offer
// and explains it. Only an explicit public quote runs for a blocked mode.
export function activated({ clicks = 0, terms, publicTerms, kind, printed, need, breakCost, breakTarget, ...action }: Activation, emit: OfferAbility): Abilities {
  const applies = (g: Game, p: Piece, side: Side) =>
    (action.side === 'both' || side === (action.side ?? p.owner)) && (!printed || printed(g, p, side))
  const reason: Requirement = (g, p, side, phase) =>
    (clicks ? actionTiming(phase) ?? needClicks(clicks, g[side].clicks) : paidTiming(phase))
    ?? need?.(g, p, side, phase)

  const offer: OfferAbility = (g, p, side, phase) =>
    applies(g, p, side) && !reason(g, p, side, phase) && !breakCost?.(g, p, side, phase) ? emit(g, p, side, phase) : []
  const unavailable: Abilities['unavailable'] = (g, p, side, phase, restrict) => {
    if (!applies(g, p, side)) return []
    const requirement = reason(g, p, side, phase)
    const cost = !requirement && breakCost?.(g, p, side, phase)
    const blocked = requirement || cost || restrict?.(action.mode, kind)
    if (!blocked) return []
    const encounterBreak = cost && !restrict && phase === 'encounter-ice' && !breakTarget?.(g, p, side, phase) && g.run?.ice?.uid
    return [{ ...(kind && { kind }), ...(encounterBreak && { encounterBreak }),
      terms: publicTerms ? publicTerms(g, p, phase) : terms, reason: blocked }]
  }
  return Object.assign(offer, { unavailable, ...(clicks && { turnActions: [action] }) })
}

export const needUnused = (g: Game, p: Piece) => usedThisTurn(g, p) ? msg('Already used this turn.') : undefined
export const needRun = (g: Game) => duringRun(g) ? undefined : msg('Only during a run.')
export const needEncounter = (g: Game) => g.run?.phase === 'encounter-ice' ? undefined : msg('Only while encountering ice.')
export const needCounter = (p: Piece, kind: Parameters<typeof counter>[1], amount = 1) =>
  p.counters[kind] >= amount ? undefined : msg('Requires {0} on this card.', counter(amount, kind))
export const needOwnTurn = (g: Game, p: Piece) => g.active === p.owner ? undefined : msg('Only during your turn.')
export const needHosted = (g: Game, p: Piece, count = 1) =>
  g.hosted(p).length >= count ? undefined : count === 1 ? msg('Requires a hosted card.') : msg('Requires {0} hosted cards.', count)
export const needCards = (cards: Piece[], zone: Message) =>
  cards.length ? undefined : msg('{0} is empty.', zone)
