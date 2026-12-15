import type { Match } from './match.ts'
import { msg } from './messages.ts'
import type { Game, Piece } from './api.ts'
import * as L from './logMessages.ts'

export const scoreCandidate = (p: Piece) => p.zone === 'installed' && p.card.type === 'agenda'

export function scoreReason(g: Match, p: Piece) {
  if (g.flags.noScore || p.marks.noScore === g.serial || p.marks.noScoreRez === g.serial)
    return msg('Prevented this turn.')
  const restriction = g.abilitiesOf(p).scoreRestriction?.(g, p)
  if (restriction) return restriction
  const required = g.advancement(p)
  if ((p.counters.advancement || 0) < required)
    return msg('Requires {0} on this card.', L.counter(required, 'advancement'))
}

export function* forfeit(g: Game, p: Piece) {
  g.move(p, 'other')
  p.marks.removed = 1
  g.report({ kind: 'forfeit', side: 'corp', id: p.id, uid: p.uid }, L.line('corp', 'score', L.text('Corp forfeits {card}', { card: L.card(p) })))
  yield* g.emit('forfeit', p)
}
