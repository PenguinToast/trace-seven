import { mechanic, type Position } from './effects.ts'
import type { Allocation } from './payments.ts'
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
    return yield* rezGroup.resolve({ g, group: group.slice(1), outcomes }, rez(g, group[0], Infinity, outcomes))
  }
  if (outcomes.length) yield* g.triggers({ event: 'rez', batch: outcomes })
}
const rezGroup = mechanic('rez-group', rezNext, child => child.rez)

type Rez = { g: Match; p: Piece; batch?: Occurrence[] }
type Price = Rez & { cost: number }

export function* rez(g: Match, p: Piece, discount = 0, batch?: Occurrence[]): Flow {
  if (!canRez(g, p, discount)) return
  const d = g.abilitiesOf(p)
  const cost = Math.max(0, rezFee(g, p) - discount)
  const free = discount === Infinity
  if (d.payRez && !free)
    return yield* rezzing.resolve({ g, p, batch, payment: 'discount' }, d.payRez(g, p, cost))
  return yield* quoteRez({ g, p, batch, cost }, free)
}

function* quoteRez(price: Price, free = false): Flow {
  const { g, p, cost } = price
  if (cost < 0 || cost > g.money('corp', 'rez', p)) return
  const extra = g.abilitiesOf(p).additionalRezCost
  if (extra && !free)
    return yield* rezzing.resolve({ ...price, payment: 'additional-cost' }, extra(g, p))
  return yield* fundRez(price)
}

// CR 8.1.2e. Choose the additional cost first. Its reactions see the
// credits paid and the card still facedown.
function* fundRez(price: Price, extra: RezPayment | null = null): Flow {
  const { g, p, cost } = price
  const payment = g.fund('corp', cost, { purpose: 'rez', target: p })
  return yield* rezzing.resolve({ ...price, payment: 'credits', extra }, payment)
}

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

type RezProgress =
  | (Rez & { payment: 'discount'; cost?: number })
  | (Price & { payment: 'additional-cost'; extra?: RezPayment })
  | (Price & { payment: 'credits'; extra: RezPayment | null })
  | (Price & { payment: 'in-kind' })
  | (Rez & { rezzed: true })

// The open allocation and its parent must describe the same committed
// price. Recomputing it here would apply today's discounts to a past quote.
export function checkRezBoundary({ choice, selection, active }: Position) {
  if (choice.choose !== 'funding-source') return
  const { payment, advance } = selection as Allocation
  const parent = active.at(-1)
  const rez = parent && 'mechanic' in parent.owner && parent.owner.mechanic === 'rez'
    ? parent.state as RezProgress : undefined
  const funding = rez && 'payment' in rez && rez.payment === 'credits' ? rez : undefined
  if (!funding && payment.purpose !== 'rez') return
  if (!funding || advance || payment.purpose !== 'rez' || payment.side !== 'corp' ||
      payment.target !== funding.p || payment.amount !== funding.cost || funding.extra === undefined ||
      !Number.isSafeInteger(payment.amount) || payment.amount <= 0)
    throw Error('Invalid rez funding commitment')
}

const rezzing = mechanic('rez', function* (state: RezProgress): Flow {
  const { g, p, batch } = state
  if ('rezzed' in state) return yield* notifyRez({ g, p, batch })
  const { cost } = state
  if (cost === undefined) throw Error('Missing rez quote')
  const price = { g, p, batch, cost }
  switch (state.payment) {
    case 'discount':
      return yield* quoteRez(price)
    case 'additional-cost':
      if (!state.extra) throw Error('Missing additional rez cost')
      return yield* fundRez(price, state.extra)
    case 'credits': {
      const { extra } = state
      if (extra === null) return yield* reveal(price)
      const payment = g.controlled('corp', () => payExtra(g, p, extra), p, 'rez')
      return yield* rezzing.resolve({ ...price, payment: 'in-kind' }, payment)
    }
    case 'in-kind':
      if (p.zone === 'installed' && !p.rezzed) return yield* reveal(price)
  }
}, (child, state) =>
  'rezzed' in state ? child.trash : state.payment === 'credits' ? child.paying :
  child.choosing('select-cards', 'bad-publicity-or-remove-tag', 'harmonic-ice-to-derez', 'additional-rez-cost', 'forfeit-for-rez-discount', 'agenda-to-forfeit') ||
  child.trash || child.event === 'forfeit' || child.event === 'derez' ||
  child.event === 'badPub' || child.event === 'removeTag', undefined, (state, event) => {
  if ('rezzed' in state) return
  if (event.kind === 'rez-quote' && state.payment === 'discount') state.cost = event.cost
  if (event.kind === 'rez-extra' && state.payment === 'additional-cost') state.extra = event.payment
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
    return yield* rezzing.resolve({ g, p, batch, rezzed: true }, g.trashMany(
      g.installed('corp').filter((t) => t !== p && t.rezzed && t.id === p.id),
      'game',
    ))
  return yield* notifyRez({ g, p, batch })
}

function* notifyRez({ g, p, batch }: Rez): Flow {
  const occurrence: Occurrence = { event: 'rez', target: p, intrinsic: g.abilitiesOf(p).rez && true }
  if (batch) batch.push(occurrence)
  else yield* g.triggers(occurrence)
}
