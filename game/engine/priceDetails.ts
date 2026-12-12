import { cards, printedFace, type Card } from '../catalog.ts'
import type { ModifierPart } from '../types.ts'
import type { ModifierObserver, Piece } from './api.ts'
import type { Match } from './match.ts'
import type { LogRef } from './transcript.ts'
import { cardName, cardReference, msg, type Message } from './messages.ts'

// Keep only rule facts across a funding choice. The title must refer to the
// public face at the time of the quote, even if a reaction flips the card.
type Print = { print: Card; face?: number }
export const priceCard = (p: Piece): Print => ({ print: p.card, face: p.marks.face })
export type PricePart = { source: Print | string; amount: number }
export type Price = { base: number; paid: number; parts: PricePart[] }

export function priceObserver(g: Match, parts: PricePart[], disclosed?: Piece): ModifierObserver {
  return (p, amount, label) => {
    // Intrinsic costs become public with the action. An explicit reference
    // can also identify a system without a physical card in an older Heist.
    const ref = label && cardReference(label)
    const source = ref ? { print: cards[ref.id], face: ref.face }
      : label && !label.args ? label.key
      : p === disclosed || g.resources.publicOrigin(p) ? priceCard(p) : undefined
    if (source && amount) parts.push({ source, amount })
  }
}

// The ledger owns where payment came from. This receipt only explains the
// price. Apply increases before reductions and stop at the zero floor.
export function recordPrice(g: Match, entry: LogRef, { base, paid, parts }: Price, extra?: Message, exchange?: ModifierPart) {
  const modifiers = parts.map(({ source, amount }) => ({
    label: typeof source === 'string' ? msg(source) : cardName(printedFace(source.print, source.face)), amount,
  }))
  if (exchange) modifiers.push(exchange)
  let remaining = base + modifiers.reduce((n, p) => n + Math.max(0, p.amount), 0)
  const applied: ModifierPart[] = []
  for (const { label, amount } of modifiers) {
    const used = Math.max(-remaining, amount)
    if (used < 0) remaining += used
    if (used) applied.push({ label, amount: used })
  }
  // An undisclosed source can change the total. Show only the net change,
  // never the number, titles or individual contributions of hidden cards.
  if (remaining !== paid) applied.push({ label: msg('Card ability'), amount: paid - remaining })
  if (!applied.length && !extra) return
  g.transcript.detail(entry, { kind: 'price', base, paid, parts: applied, ...(extra && { extra }) })
}
