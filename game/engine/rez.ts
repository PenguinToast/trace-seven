import type { Flow, Piece } from './api.ts'
import type { Match } from './match.ts'
import { creditText, title } from './pieces.ts'
import type { Occurrence } from './state.ts'

export function rezFee(g: Match, p: Piece) {
  return Math.max(0, (p.card.cost ?? 0) + (g.abilitiesOf(p).cost?.(g, p) ?? 0) + g.mod('rezCost', p))
}

export function rezShortfall(g: Match, p: Piece, discount = 0) {
  const minimum = rezFee(g, p) - discount - (g.abilitiesOf(p).rezDiscount?.(g, p) ?? 0)
  return Math.max(0, minimum - g.money('corp', 'rez', p))
}

export function canRez(g: Match, p: Piece, discount = 0) {
  if (p.marks.noScoreRez === g.serial) return false
  return (
    p.zone === 'installed' &&
    !p.rezzed &&
    p.card.type !== 'agenda' &&
    (g.abilitiesOf(p).canRez?.(g, p, discount) ?? true) &&
    rezShortfall(g, p, discount) === 0
  )
}

export function* rezFreeGroup(g: Match, group: Piece[]): Flow {
  const outcomes: Occurrence[] = []
  for (const t of group) yield* rez(g, t, Infinity, outcomes)
  if (outcomes.length) yield* g.triggers({ event: 'rez', batch: outcomes })
}

export function* rez(g: Match, p: Piece, discount = 0, batch?: Occurrence[]): Flow {
  if (!canRez(g, p, discount)) return
  const d = g.abilitiesOf(p)
  let cost = Math.max(0, rezFee(g, p) - discount)
  if (d.payRez && discount !== Infinity) cost = yield* d.payRez(g, p, cost)
  if (cost < 0 || cost > g.money('corp', 'rez', p)) return
  // CR 8.1.2e. Choose the additional cost first. Its reactions see the
  // credits paid and the card still facedown.
  const extra = d.additionalRezCost && discount !== Infinity ? yield* d.additionalRezCost(g, p) : undefined
  yield* g.fund('corp', cost, 'rez', p)
  if (extra) {
    yield* g.controlled('corp', extra, p, 'Rez')
    if (p.zone !== 'installed' || p.rezzed) return
  }
  if (p.card.type === 'ice') g.flags.iceRezzed = (g.flags.iceRezzed || 0) + 1
  p.rezzed = true
  g.resources.publish(p, 'Rez')
  if (d.recurring) g.store(p, Math.max(0, d.recurring - (p.counters.credit || 0)))
  g.log('Corp rezzes ' + title(p) + ' for ' + creditText(cost))
  g.disclosure++
  if (p.card.unique)
    yield* g.trashMany(
      g.installed('corp').filter((t) => t !== p && t.rezzed && t.id === p.id),
      'game',
    )
  if (batch) batch.push({ event: 'rez', target: p, extra: d.rez })
  else yield* g.triggers({ event: 'rez', target: p, extra: d.rez })
}
