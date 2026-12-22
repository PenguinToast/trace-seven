import { declaresRule } from '../reboot.ts'
import { setDerezzed } from './pieces.ts'
import { stampPrefix } from './encounterSubs.ts'
import { mechanic } from './effects.ts'
import { forfeit } from './agenda.ts'
import { msg } from './messages.ts'
import * as L from './logMessages.ts'
import { registry, waiveRezCredits, type Flow, type ModifierObserver, type Piece, type RezPayment } from './api.ts'
import { addedCost, collectPrice, grantedAdjustment, menuPrice, quotePrice, recordPrice, type PricePart } from './priceDetails.ts'
import { declarationReason } from './persistentChoices.ts'
import type { Match } from './match.ts'
import type { Occurrence } from './state.ts'

const extraRez = (g: Match, p: Piece) =>
  (p.marks.extraRezTurn === g.serial ? p.marks.extraRez : 0) + g.mod('additionalRezCredits', p)

function rezAdjustment(g: Match, p: Piece, contribute?: ModifierObserver) {
  const intrinsic = g.abilitiesOf(p).cost?.(g, p) ?? 0
  if (intrinsic) contribute?.(p, intrinsic)
  return intrinsic + g.mod('rezCost', p, undefined, contribute)
}

export function rezCost(g: Match, p: Piece) {
  return Math.max(0, (p.card.cost ?? 0) + rezAdjustment(g, p))
}

export function rezFee(g: Match, p: Piece) {
  return rezCost(g, p) + extraRez(g, p)
}

export const rezQuote = (g: Match, p: Piece) => {
  const quote = menuPrice(g, p, p.card.cost ?? 0, observe => rezAdjustment(g, p, observe))
  quote.cost += extraRez(g, p)
  return quote
}

export function rezShortfallHint(g: Match, p: Piece, discount = 0, quote = rezQuote(g, p)) {
  const cost = Math.max(discount === Infinity ? 0 : extraRez(g, p), quote.cost - discount - (g.abilitiesOf(p).rezDiscount?.(g, p) ?? 0))
  const short = cost - g.money('corp', 'rez', p)
  if (short <= 0) return
  const reason = g.abilitiesOf(p).rezDiscount
    ? msg('Rezzing costs at least {0}₡. You’re {1}₡ short.', cost, short)
    : msg('Rezzing costs {0}₡. You’re {1}₡ short.', cost, short)
  return addedCost(quote.parts, undefined, reason)
}

export const rezCandidate = (p: Piece) =>
  p.zone === 'installed' && !p.rezzed && !p.faceup && p.card.type !== 'agenda'

export function rezReason(g: Match, p: Piece, discount = 0, quote?: ReturnType<typeof rezQuote>) {
  if (discount !== Infinity && p.card.type !== 'ice' && !g.corp.hand.length && g.mod('randomRezTrash', p)) return msg('Not enough cards in HQ.')
  if (g.run && g.flags.blockOuterIce && p.card.type === 'ice' && g.servers.find(t => t.id === p.server)?.ice.at(-1) === p)
    return msg('Cannot rez')
  if (p.card.type !== 'ice' && g.mod('noRezRoot')) return msg('Cannot rez')
  if (g.run && p.card.type === 'ice' && (g.run.iceRezzesRemaining === 0 || g.mod('noRezIce', p))) return msg('Cannot rez')
  if (p.marks.noScoreRez === g.serial || p.marks.noRezThrough >= g.serial || p.marks.lockUntilCorpTurn)
    return declarationReason(g, 'scoreRezLock', p) ?? msg('Prevented this turn.')
  return g.abilitiesOf(p).rezRestriction?.(g, p, discount) ?? rezShortfallHint(g, p, discount, quote)
}

export function canRez(g: Match, p: Piece, discount = 0) {
  return rezCandidate(p) && !rezReason(g, p, discount)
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

type Rez = {
  g: Match; p: Piece; batch?: Occurrence[]; source?: Piece
  parts?: PricePart[]
  randomTrash?: true
  additional?: RezPayment
  exchange?: { payment: RezPayment; amount: number }
}
type Price = Rez & { cost: number }

export function* rez(g: Match, p: Piece, discount = 0, batch?: Occurrence[], requireRezCost = false): Flow {
  if (!canRez(g, p, discount)) return
  const d = g.abilitiesOf(p)
  const free = discount === Infinity
  const waived = free || discount === waiveRezCredits
  const source = g.resources.grantedBy(p)
  const base = p.card.cost ?? 0
  const modifiers = waived ? [] : collectPrice(g, p, observe => rezAdjustment(g, p, observe)).parts
  if (discount) modifiers.push(grantedAdjustment(source, waived ? -base : -discount))
  const { paid: cost, parts } = quotePrice(base, modifiers)
  const pending = { g, p, batch, source, cost, parts }
  if (d.payRez && !free && !(requireRezCost && d.replacesRezCost))
    return yield* rezzing.resolve({ ...pending, payment: 'discount' }, d.payRez(g, p, cost))
  return yield* quoteRez(pending, free)
}

function* quoteRez(price: Price, free = false): Flow {
  const { g, p } = price
  const surcharge = free ? 0 : extraRez(g, p)
  if (surcharge) {
    price.cost += surcharge
    price.parts = [...price.parts ?? [], { source: null, amount: surcharge }]
  }
  const cost = price.cost
  if (cost < 0 || cost > g.money('corp', 'rez', p)) return
  if (!free && p.card.type !== 'ice' && g.mod('randomRezTrash', p)) price.randomTrash = true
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
      setDerezzed(g, cost.card, 'corp')
      g.logBoard({ kind: 'derez', uid: cost.card.uid }, L.corp(L.text('Corp derezzes {card}', { card: L.card(cost.card) })))
      return yield* g.emit('derez', cost.card)
    case 'forfeit': return yield* forfeit(g, cost.card)
    case 'trash': return yield* g.trashAsCost(cost.card)
    case 'reveal-trash':
      g.revealCards('corp', cost.cards)
      return yield* g.trashMany(cost.cards, 'corp', 'faceup')
    case 'remove-tag': return yield* g.removeTags(1, p, 'rez')
    case 'bad-publicity': return yield* g.badPublicity(1)
  }
}

// Cost reactions run while the incoming card is still hidden. Link the
// payment to that card only on the later, successful public rez.
function additionalCost(extra: RezPayment): L.Message {
  switch (extra.kind) {
    case 'derez': return L.text('Derezzed {card}', { card: L.card(extra.card) })
    case 'forfeit': return msg('Forfeit {0}', L.card(extra.card))
    case 'trash': return msg('Trash {0}', L.card(extra.card))
    case 'reveal-trash': return msg('Reveal and trash {0}', L.list(extra.cards))
    case 'remove-tag': return msg('Remove 1 tag')
    case 'bad-publicity': return msg('Take 1 bad publicity')
  }
}

type RezProgress =
  | (Rez & { payment: 'discount'; cost?: number })
  | (Price & { payment: 'additional-cost'; extra?: RezPayment })
  | (Price & { payment: 'credits'; extra: RezPayment | null })
  | (Price & { payment: 'in-kind' })
  | (Rez & { rezzed: true })

const rezzing = mechanic('rez', function* (state: RezProgress): Flow {
  const { g, p, batch } = state
  if ('rezzed' in state) return yield* notifyRez({ g, p, batch })
  const { cost } = state
  if (cost === undefined) throw Error('Missing rez quote')
  const { source, parts, additional, exchange } = state
  const price = { g, p, batch, cost, source, parts, additional, exchange, ...(state.randomTrash && { randomTrash: true as const }) }
  switch (state.payment) {
    case 'discount':
      return yield* quoteRez(price)
    case 'additional-cost':
      if (!state.extra) throw Error('Missing additional rez cost')
      return yield* fundRez(price, state.extra)
    case 'credits': {
      const { extra } = state
      if (extra === null) return yield* finishCosts(price)
      const payment = g.controlled('corp', () => payExtra(g, p, extra), p, 'rez')
      return yield* rezzing.resolve({ ...price, payment: 'in-kind', additional: extra }, payment)
    }
    case 'in-kind':
      if (p.zone === 'installed' && !p.rezzed) return yield* finishCosts(price)
  }
}, (child, state) => {
  if ('rezzed' in state) return child.trash
  switch (state.payment) {
    case 'credits': return child.pays('corp', state.p, state.cost, 'rez')
    case 'in-kind':
      return child.trash || child.event === 'forfeit' || child.event === 'derez' ||
        child.event === 'badPub' || child.event === 'removeTag'
    case 'discount': case 'additional-cost': {
      // The printed cost can ask a question directly or remain active
      // while resolving its own nested reactions before quoting the price.
      const { choice } = child.position
      if (child.child) return !!child.card && declaresRule(state.p.id, child.card)
      return child.selection.p === state.p && (choice.mechanic === 'rez' || !!choice.card && declaresRule(state.p.id, choice.card))
    }
  }
}, undefined, (state, event) => {
  if ('rezzed' in state) return
  if (event.kind === 'rez-quote' && state.payment === 'discount') {
    // The card owns the exchange and reports the actual saving. Earlier
    // pending choices did not yet store the pre-exchange cost.
    if (state.cost !== undefined && event.cost !== state.cost - (event.discount?.amount ?? 0))
      throw Error('Rez exchange does not match the quoted cost')
    state.cost = event.cost
    if (event.discount?.amount) state.exchange = event.discount
    else if (event.discount) state.additional = event.discount.payment
  }
  if (event.kind === 'rez-extra' && state.payment === 'additional-cost') state.extra = event.payment
})

function* finishCosts(price: Price): Flow {
  if (!price.randomTrash) return yield* reveal(price)
  delete price.randomTrash
  const { g } = price
  if (!g.corp.hand.length) return
  const card = g.corp.hand[g.random(g.corp.hand.length)]
  return yield* rezzing.resolve({ ...price, payment: 'in-kind' }, g.trashMany([card], 'corp'))
}

// A successful rez consumes the same allowance in the paid-window preview.
export function noteIceRez(g: Match) {
  g.flags.iceRezzed = (g.flags.iceRezzed || 0) + 1
  if (g.run?.iceRezzesRemaining) g.run.iceRezzesRemaining--
}

function* reveal({ g, p, batch, source, cost, parts, additional, exchange }: Price): Flow {
  const d = g.abilitiesOf(p)
  if (p.card.type === 'ice') noteIceRez(g)
  // Clear a previous rez's declarations before the card becomes active.
  // Other triggers may resolve before this card makes its new choice.
  const prefix = registry[p.id].rezMarkPrefix
  if (prefix) for (const key of Object.keys(p.marks)) if (key.startsWith(prefix)) delete p.marks[key]
  p.rezzed = true
  if (g.abilitiesOf(p).bioroidPrefix) stampPrefix(g, p)
  g.resources.publish(p, 'rez')
  const via = source && L.card(source)
  const entry = g.logBoard({ kind: 'rez', uid: p.uid }, L.line('corp', p.card.type === 'ice' ? 'ice' : 'other',
    L.text('Corp rezzes {card} for {credits}', { card: L.card(p), credits: L.credits(cost) }), via))
  if (parts || additional || exchange)
    recordPrice(g, entry, { base: p.card.cost ?? 0, paid: cost, parts: parts ?? [] },
      additional && additionalCost(additional), exchange && { label: additionalCost(exchange.payment), amount: -exchange.amount })
  g.resources.claim(entry, 'rez', p)
  g.resources.anchor(p, 'rez', entry)
  const recurring = d.recurringAmount?.(g, p) ?? d.recurring
  if (recurring != null) delete p.marks.spentRecurring
  if (recurring) g.store(p, Math.max(0, recurring - (p.counters.credit || 0)), 'rez')
  if (p.card.type === 'ice') {
    g.heistEffects?.iceRezzed(g)
    if (g.deckIncludes('runner', d => !!d.tracksRezTurn) || g.rig.some(t => registry[t.id].tracksRezTurn)) p.marks.iceRezzedTurn = g.serial
    if (registry[g.corp.identity.id].tracksFirstIceRez || registry[g.runner.identity.id].tracksFirstIceRez)
      p.marks.iceRez = g.flags.iceRezzed
  }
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
