import type { Match } from './match.ts'
import { msg } from './messages.ts'
import type { Game, ModifierObserver, Piece } from './api.ts'
import * as L from './logMessages.ts'
import { declarationReason, turnChoice } from './persistentChoices.ts'
import { pointValue } from './playerStats.ts'
import { menuPrice } from './priceDetails.ts'
import { namedReason } from './requirements.ts'

export const scoreCandidate = (p: Piece) => p.zone === 'installed' && p.card.type === 'agenda'

export function preventScoring(g: Game, source: Piece) {
  g.flags.noScore = 1
  turnChoice(g, source, { rule: 'scoreLock' })
}

export function advancementAdjustment(g: Match, p: Piece, observe?: ModifierObserver) {
  const intrinsic = g.abilitiesOf(p).requirement?.(g, p) ?? 0
  if (intrinsic) observe?.(p, intrinsic)
  return intrinsic + g.mod('advancement', p, undefined, observe)
}

export function scoreRestriction(g: Match, p: Piece) {
  if (g.flags.noScore) return declarationReason(g, 'scoreLock') ?? msg('Prevented this turn.')
  if (p.marks.noScore === g.serial) return declarationReason(g, 'scoreLock', p) ?? msg('Prevented this turn.')
  if (p.marks.noScoreRez === g.serial || p.marks.lockUntilCorpTurn) return declarationReason(g, 'scoreRezLock', p) ?? msg('Prevented this turn.')
  if (p.installed === g.serial && g.mod('blockFastScore', p)) return msg('Installed this turn.')
  return g.abilitiesOf(p).scoreRestriction?.(g, p)
}

export function scoreReason(g: Match, p: Piece) {
  const restriction = scoreRestriction(g, p)
  if (restriction) return restriction
  const { cost, parts } = menuPrice(g, p, p.card.advancement ?? 0, observe => advancementAdjustment(g, p, observe))
  if ((p.counters.advancement || 0) >= cost) return
  const reason = msg('Requires {0} on this card.', L.counter(cost, 'advancement'))
  return parts ? namedReason(reason, parts.filter(p => p.amount > 0).map(p => p.label)) : reason
}

export function* forfeit(g: Game, p: Piece) {
  return yield* forfeitGroup(g, [p])
}

// One instruction can forfeit several agendas from the same score area.
// Quote all point values before leaving play, then open one reaction window.
export function* forfeitGroup(g: Game, agendas: Piece[]) {
  if (!agendas.length) return
  const side = g.runner.scored.includes(agendas[0]) ? 'runner' : 'corp'
  const hosted = agendas.flatMap(p => g.hosted(p))
  const values = agendas.map(p => ({ p, points: 0 - pointValue(g, p) }))
  for (const { p, points } of values) {
    g.move(p, 'other')
    p.marks.removed = 1
    g.flags['forfeitedPoints:' + p.uid] = -points
    g.report({ kind: 'forfeit', side, id: p.id, uid: p.uid, points }, L.line(side, 'score', L.text(side === 'corp' ? 'Corp forfeits {card}' : 'Runner forfeits {card}', { card: L.card(p) })))
  }
  return yield* g.forfeitReactions(agendas, side, hosted)
}
