import { after, follow } from './effects.ts'
import { forfeit } from './cards/shared/extras.ts'
import type { RezPayment } from './api.ts'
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
  return yield* rezNext({ g, group, outcomes: [] })
}

type FreeRez = { g: Match; group: Piece[]; outcomes: Occurrence[] }
function* rezNext({ g, group, outcomes }: FreeRez): Flow {
  if (group.length) {
    return yield* follow(rez(g, group[0], Infinity, outcomes), nextFreeRez, { g, group: group.slice(1), outcomes })
  }
  if (outcomes.length) yield* g.triggers({ event: 'rez', batch: outcomes })
}
const nextFreeRez = after({ do: 'rez-remaining-cards' }, rezNext)

type Rez = { g: Match; p: Piece; batch?: Occurrence[] }
type Price = Rez & { cost: number }

export function* rez(g: Match, p: Piece, discount = 0, batch?: Occurrence[]): Flow {
  if (!canRez(g, p, discount)) return
  const d = g.abilitiesOf(p)
  const cost = Math.max(0, rezFee(g, p) - discount)
  const data = { g, p, batch, free: discount === Infinity }
  if (d.payRez && !data.free) return yield* follow(d.payRez(g, p, cost), quotedRez, data)
  return yield* quoteRez(data, cost)
}

function* quoteRez({ g, p, batch, free }: Rez & { free: boolean }, cost: number): Flow {
  if (cost < 0 || cost > g.money('corp', 'rez', p)) return
  const extra = g.abilitiesOf(p).additionalRezCost
  if (extra && !free) return yield* follow(extra(g, p), chosenCost, { g, p, batch, cost })
  return yield* fundRez({ g, p, batch, cost })
}
const quotedRez = after({ rez: 'discount' }, quoteRez)

// CR 8.1.2e. Choose the additional cost first. Its reactions see the
// credits paid and the card still facedown.
function* fundRez(price: Price, extra?: RezPayment): Flow {
  const { g, p, cost } = price
  return yield* follow(g.fund('corp', cost, { purpose: 'rez', target: p }), paidRez, { price, extra })
}
const chosenCost = after({ rez: 'additional-cost' }, fundRez)

function* payExtra(g: Match, p: Piece, cost: RezPayment): Flow {
  switch (cost.kind) {
    case 'derez':
      cost.card.rezzed = false
      g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card(cost.card.card.title) })))
      return yield* g.emit('derez', cost.card)
    case 'forfeit': return yield* forfeit(g, cost.card)
    case 'reveal-trash':
      g.revealCards('corp', cost.cards)
      return yield* g.trashMany(cost.cards, 'corp', 'faceup')
    case 'remove-tag': return yield* g.removeTags(1, p, 'rez')
    case 'bad-publicity': return yield* g.badPublicity(1)
  }
}

const paidRez = after({ rez: 'credits' }, function* ({ price, extra }: { price: Price; extra?: RezPayment }): Flow {
  const { g, p } = price
  if (extra) return yield* follow(g.controlled('corp', () => payExtra(g, p, extra), p, 'rez'), finishCost, price)
  return yield* reveal(price)
})
const finishCost = after({ rez: 'payment-in-kind' }, function* (price: Price): Flow {
  if (price.p.zone === 'installed' && !price.p.rezzed) yield* reveal(price)
})

function* reveal({ g, p, batch, cost }: Price): Flow {
  const d = g.abilitiesOf(p)
  if (p.card.type === 'ice') g.flags.iceRezzed = (g.flags.iceRezzed || 0) + 1
  // Clear a previous rez's declarations before the card becomes active.
  // Other triggers may resolve before this card makes its new choice.
  const prefix = registry[p.id].rezMarkPrefix
  if (prefix) for (const key of Object.keys(p.marks)) if (key.startsWith(prefix)) delete p.marks[key]
  p.rezzed = true
  g.resources.publish(p, 'rez')
  if (d.recurring) g.store(p, Math.max(0, d.recurring - (p.counters.credit || 0)))
  g.log(L.line('corp', p.card.type === 'ice' ? 'ice' : 'other', L.text('Corp rezzes {card} for {credits}',
    { card: L.card(title(p)), credits: L.credits(cost) })))
  if (p.card.type === 'ice') g.heistEffects?.iceRezzed(g)
  g.disclose()
  if (p.card.unique)
    return yield* follow(g.trashMany(
      g.installed('corp').filter((t) => t !== p && t.rezzed && t.id === p.id),
      'game',
    ), conflictsCleared, { g, p, batch })
  return yield* notifyRez({ g, p, batch })
}

function* notifyRez({ g, p, batch }: Rez): Flow {
  const occurrence: Occurrence = { event: 'rez', target: p, intrinsic: g.abilitiesOf(p).rez && true }
  if (batch) batch.push(occurrence)
  else yield* g.triggers(occurrence)
}
const conflictsCleared = after({ rez: 'uniqueness' }, notifyRez)
