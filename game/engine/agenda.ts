import type { Match } from './match.ts'
import { msg } from './messages.ts'
import type { Game, Piece } from './api.ts'
import * as L from './logMessages.ts'
import { declarationReason, turnChoice } from './persistentChoices.ts'
import { menuPrice } from './priceDetails.ts'
import { sourcedReason } from './requirements.ts'

export const scoreCandidate = (p: Piece) => p.zone === 'installed' && p.card.type === 'agenda'

export function preventScoring(g: Game, source: Piece) {
  g.flags.noScore = 1
  turnChoice(g, source, { rule: 'scoreLock' })
}

export function scoreReason(g: Match, p: Piece) {
  if (g.flags.noScore) return declarationReason(g, 'scoreLock') ?? msg('Prevented this turn.')
  if (p.marks.noScore === g.serial) return declarationReason(g, 'scoreLock', p) ?? msg('Prevented this turn.')
  if (p.marks.noScoreRez === g.serial) return declarationReason(g, 'scoreRezLock', p) ?? msg('Prevented this turn.')
  const restriction = g.abilitiesOf(p).scoreRestriction?.(g, p)
  if (restriction) return restriction
  const { cost, sources } = menuPrice(p, observe => g.advancement(p, observe))
  if ((p.counters.advancement || 0) >= cost) return
  const reason = msg('Requires {0} on this card.', L.counter(cost, 'advancement'))
  return sources ? sourcedReason(g, reason, sources) : reason
}

export function* forfeit(g: Game, p: Piece) {
  g.move(p, 'other')
  p.marks.removed = 1
  g.report({ kind: 'forfeit', side: 'corp', id: p.id, uid: p.uid }, L.line('corp', 'score', L.text('Corp forfeits {card}', { card: L.card(p) })))
  yield* g.emit('forfeit', p)
}
