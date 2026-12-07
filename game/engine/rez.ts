import { msg } from './messages.ts'
import * as L from './logMessages.ts'
import { registry, type Flow, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { title } from './pieces.ts'
import type { Occurrence } from './state.ts'

export function rezFee(g: Match, p: Piece) {
  return Math.max(0, (p.card.cost ?? 0) + (g.abilitiesOf(p).cost?.(g, p) ?? 0) + g.mod('rezCost', p))
}

function minimumRez(g: Match, p: Piece, discount = 0) {
  return Math.max(0, rezFee(g, p) - discount - (g.abilitiesOf(p).rezDiscount?.(g, p) ?? 0))
}

export function rezShortfallHint(g: Match, p: Piece) {
  const cost = minimumRez(g, p)
  const short = cost - g.money('corp', 'rez', p)
  if (short <= 0) return
  return g.abilitiesOf(p).rezDiscount
    ? msg('Rezzing costs at least {0}₡. You’re {1}₡ short.', cost, short)
    : msg('Rezzing costs {0}₡. You’re {1}₡ short.', cost, short)
}

export function canRez(g: Match, p: Piece, discount = 0) {
  if (p.marks.noScoreRez === g.serial) return false
  return (
    p.zone === 'installed' &&
    !p.rezzed &&
    p.card.type !== 'agenda' &&
    (g.abilitiesOf(p).canRez?.(g, p, discount) ?? true) &&
    minimumRez(g, p, discount) <= g.money('corp', 'rez', p)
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
  yield* g.fund('corp', cost, { purpose: 'rez', target: p })
  if (extra) {
    yield* g.controlled('corp', extra, p, 'Rez')
    if (p.zone !== 'installed' || p.rezzed) return
  }
  if (p.card.type === 'ice') g.flags.iceRezzed = (g.flags.iceRezzed || 0) + 1
  // Clear a previous rez's declarations before the card becomes active.
  // Other triggers may resolve before this card makes its new choice.
  const prefix = registry[p.id].rezMarkPrefix
  if (prefix) for (const key of Object.keys(p.marks)) if (key.startsWith(prefix)) delete p.marks[key]
  p.rezzed = true
  g.resources.publish(p, 'Rez')
  if (d.recurring) g.store(p, Math.max(0, d.recurring - (p.counters.credit || 0)))
  g.log(L.line('corp', p.card.type === 'ice' ? 'ice' : 'other', L.text('Corp rezzes {card} for {credits}',
    { card: L.card(title(p)), credits: L.credits(cost) })))
  if (p.card.type === 'ice') g.heistEffects?.iceRezzed(g)
  g.disclose()
  if (p.card.unique)
    yield* g.trashMany(
      g.installed('corp').filter((t) => t !== p && t.rezzed && t.id === p.id),
      'game',
    )
  if (batch) batch.push({ event: 'rez', target: p, extra: d.rez })
  else yield* g.triggers({ event: 'rez', target: p, extra: d.rez })
}
