import { cards, printedFace, type Card } from '../catalog.ts'
import type { ModifierPart } from '../types.ts'
import type { ModifierObserver, Piece } from './api.ts'
import type { Match } from './match.ts'
import type { LogRef } from './transcript.ts'
import { cardName, cardReference, msg, type Message } from './messages.ts'

// Save only the public printing as it was when the price was quoted.
// A null source represents an observed adjustment with no public name.
type Print = { print: Card; face?: number }
const priceCard = (p: Piece): Print => ({ print: p.card, face: p.marks.face })
export type PricePart = { source: Print | string | null; amount: number }
export type Price = { base: number; paid: number; parts: PricePart[] }

export function grantedAdjustment(source: Piece | undefined, amount: number): PricePart {
  return { source: source ? priceCard(source) : null, amount }
}

// Menus can use the numeric rule alone. On execution the same calculation
// must account for every adjustment, even if the price will floor to zero.
export function collectPrice(g: Match, disclosed: Piece | undefined, evaluate: (observe: ModifierObserver) => number) {
  const parts: PricePart[] = []
  const adjustment = evaluate((p, amount, label) => {
    if (!amount) return
    // Heist rules can name a system that has no physical card.
    const ref = label && cardReference(label)
    const source = ref ? { print: cards[ref.id], face: ref.face }
      : label && !label.args ? label.key
      : p === disclosed || g.resources.publicOrigin(p) ? priceCard(p) : null
    parts.push({ source, amount })
  })
  if (parts.reduce((sum, p) => sum + p.amount, 0) !== adjustment)
    throw Error('Price modifiers do not match the rule adjustment')
  return { adjustment, parts }
}

// Apply increases before reductions. Combine private contributions before
// clipping so neither their count nor their order leaks through the receipt.
export function quotePrice(base: number, parts: PricePart[]): Price {
  if (!parts.length) return { base, paid: base, parts }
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
    const amount = Math.max(-paid, part.amount)
    if (amount < 0) paid += amount
    if (amount) applied.push(amount === part.amount ? part : { ...part, amount })
  }
  return { base, paid, parts: applied }
}

// The action has paid this quote. Only translate its facts here. The
// resource ledger records which accounts supplied the credits.
export function recordPrice(g: Match, entry: LogRef, { base, paid, parts }: Price, extra?: Message, exchange?: ModifierPart) {
  const modifiers = parts.map(({ source, amount }) => ({
    label: source === null ? msg('Card ability')
      : typeof source === 'string' ? msg(source) : cardName(printedFace(source.print, source.face)),
    amount,
  }))
  if (exchange) modifiers.push(exchange)
  if (modifiers.reduce((sum, p) => sum + p.amount, base) !== paid)
    throw Error('Price receipt does not match the payment')
  if (!modifiers.length && !extra) return
  g.transcript.detail(entry, { kind: 'price', base, paid, parts: modifiers, ...(extra && { extra }) })
}
