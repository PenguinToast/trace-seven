import { nativePayments } from './native.ts'
import { nativeQuote } from './nativePayments.ts'
import { cards, printedFace, type Card } from '../catalog.ts'
import type { ModifierPart } from '../types.ts'
import type { Game, ModifierObserver, Piece } from './api.ts'
import type { Match } from './match.ts'
import { additionalCost, paymentAmount, signedCost } from './actionTerms.ts'
import { namedReason } from './requirements.ts'
import type { EventRef } from './transcript.ts'
import { catalogKey, cardName, cardReference, joinMessages, msg, type Message } from './messages.ts'

// Save only the public printing as it was when the price was quoted.
// A null source represents an observed adjustment with no public name.
type Print = { print: Card; face?: number }
const priceCard = (p: Piece): Print => ({ print: p.card, face: p.marks.face })
export type PricePart = { source: Print | string | null; amount: number }
export type Price = { base: number; paid: number; parts: PricePart[] }

export type MenuPrice = { cost: number; added: number; parts?: ModifierPart[] }

// Use the receipt's applied adjustments whenever an external charge
// needs explaining. Discounts alone leave the control uncluttered.
export function menuPrice(g: Game, target: Piece, base: number, evaluate: (observe: ModifierObserver) => number, discount = 0, minimum = 0): MenuPrice {
  if (discount === Infinity) return { cost: 0, added: 0 }
  const { adjustment, parts, intrinsic } = collectPrice(g, target, evaluate)
  if (!parts.some(p => p.source !== intrinsic && p.amount > 0) && discount >= 0)
    return { cost: Math.max(minimum, base + adjustment - discount), added: 0 }
  if (discount) parts.push(grantedAdjustment(undefined, -discount))
  const price = quotePrice(base, parts, minimum)
  let added = 0
  for (const part of price.parts)
    if (part.source !== intrinsic && part.amount > 0) added += part.amount
  if (!added) return { cost: price.paid, added }
  return { cost: price.paid, added, parts: price.parts.filter(p => p.source !== intrinsic || p.amount < 0).map(publicPart) }
}

// Keep a single source compact. When several adjustments apply, show
// each with its own signed amount, grouping copies of the same printing.
export function addedCost(credits?: ModifierPart[], clicks?: ModifierPart[], shortfall?: Message) {
  if (!credits?.length && !clicks?.length) return shortfall
  type Row = { label: Message; credits: number; clicks: number; sign: string }
  const rows = new Map<string, Row>()
  function add(parts: ModifierPart[] | undefined, unit: 'credits' | 'clicks') {
    for (const { label, amount } of parts ?? []) {
      const sign = amount < 0 ? '−' : '+'
      const key = sign + JSON.stringify(label)
      let row = rows.get(key)
      if (!row) rows.set(key, row = { label, credits: 0, clicks: 0, sign })
      row[unit] += Math.abs(amount)
    }
  }
  add(credits, 'credits')
  add(clicks, 'clicks')
  const lines: Message[] = []
  for (const { label, clicks, credits, sign } of rows.values()) {
    const amount = paymentAmount(clicks, credits)
    if (rows.size === 1) return namedReason(shortfall ?? additionalCost(amount), [label])
    lines.push(signedCost(label, amount, sign))
  }
  if (shortfall) lines.push(shortfall)
  return joinMessages(lines, '\n')
}

export function grantedAdjustment(source: Piece | undefined, amount: number): PricePart {
  return { source: source ? priceCard(source) : null, amount }
}

// Keep the incoming copy distinct from an external modifier with the
// same printed name. Only the public parts enter receipts and saves.
export function collectPrice(g: Game, disclosed: Piece | undefined, evaluate: (observe: ModifierObserver) => number) {
  const parts: PricePart[] = []
  let intrinsic: Print | undefined
  const adjustment = evaluate((p, amount, label) => {
    if (!amount) return
    // Heist rules can name a system that has no physical card.
    const ref = label && cardReference(label)
    const source = ref ? { print: cards[ref.id], face: ref.face }
      : label && !label.args ? label.key
      : p === disclosed ? (intrinsic ??= priceCard(p))
      : g.attribution(undefined, p).length ? priceCard(p) : null
    parts.push({ source, amount })
  })
  if (parts.reduce((sum, p) => sum + p.amount, 0) !== adjustment)
    throw Error('Price modifiers do not match the rule adjustment')
  return { adjustment, parts, intrinsic }
}

// Apply increases before reductions. Combine private contributions before
// clipping so neither their count nor their order leaks through the receipt.
// Additional credit costs remain payable even if discounts exceed the
// ordinary cost (CR 1.16.4–5). They are included among the positive parts.
export function quotePrice(base: number, parts: PricePart[], minimum = 0): Price {
  if (!parts.length) return { base, paid: base, parts }
  if (nativePayments) return nativeQuote(base, parts, minimum)
  const publicParts: PricePart[] = []
  let hidden = 0
  for (const part of parts) {
    if (part.source === null) hidden += part.amount
    else if (part.amount) publicParts.push(part)
  }
  if (hidden) publicParts.push({ source: null, amount: hidden })
  let paid = base + publicParts.reduce((sum, p) => sum + Math.max(0, p.amount), 0)
  const applied: PricePart[] = []
  for (const part of publicParts) {
    const amount = Math.max(minimum - paid, part.amount)
    if (amount < 0) paid += amount
    if (amount) applied.push(amount === part.amount ? part : { ...part, amount })
  }
  return { base, paid, parts: applied }
}

export function publicPart({ source, amount }: PricePart): ModifierPart {
  const label = source === null ? msg('Card ability')
    : typeof source === 'string' ? msg(catalogKey(source)) : cardName(printedFace(source.print, source.face))
  return { label, amount }
}

// The action has paid this quote. Only translate its facts here. The
// resource ledger records which accounts supplied the credits.
export function recordPrice(g: Match, entry: EventRef, { base, paid, parts }: Price, extra?: Message, exchange?: ModifierPart) {
  const modifiers = parts.map(publicPart)
  if (exchange) modifiers.push(exchange)
  if (modifiers.reduce((sum, p) => sum + p.amount, base) !== paid)
    throw Error('Price receipt does not match the payment')
  if (!modifiers.length && !extra) return
  g.transcript.detail(entry, { kind: 'price', base, paid, parts: modifiers, ...(extra && { extra }) })
}
