import { cards } from '../../catalog.ts'
import type { Action, View } from '../../types.ts'

// Hosted cards, identities and ice can offer the same kinds of activations
// as cards on the mat. Merge by action identity, never by title or price.
export function encounterOffers(panel: Action[], quick: Action[], fullGrip: (a: Action) => boolean,
  inspecting: boolean, live: number) {
  const all = [...new Set([...quick, ...panel])]
  const full = all.filter(a => a.dynamic === 'auto-pump-and-break' || (!inspecting && fullGrip(a)))
  const covered = new Set(full.map(a => a.card))
  const other = all.filter(a => !full.includes(a) &&
    !(a.fullBreakActivation && covered.has(a.card) && (live === 1 || (!inspecting && a.breakQuote))))
  return { full, other }
}

// A confirmation and a numbered menu can both prevent damage. Keep
// the original actions, and leave incomplete or mixed menus intact.
export function preventionMenu(actions: Action[], incoming?: View['incomingDamage']) {
  const declines = actions.filter(a => a.answer === false || a.pickPurpose === 'preventDamage' && a.mode === 0)
  if (declines.length !== 1 || actions.length < 2) return
  const skip = declines[0]
  if (skip.kind !== 'choice' || skip.terms) return
  const offers = []
  let hit = incoming
  for (const a of actions) {
    if (a === skip) continue
    const terms = a.terms
    if (!terms || a.kind !== 'choice') return
    const quote = terms.prevention
    // Older numbered offers have a price and use the amount as their mode.
    const amount = quote?.amount ?? (a.pickPurpose === 'preventDamage' ? a.mode : undefined)
    if (typeof amount !== 'number' || !Number.isSafeInteger(amount) || amount < 1) return
    if (skip.answer === false ? !a.answer || actions.length !== 2
      : a.pickPurpose !== 'preventDamage' || amount !== a.mode) return
    if (!!terms.cost === !!quote?.gain) return
    if (quote?.avoids) {
      if (incoming || actions.length !== 2) return
      hit = { amount, type: quote.avoids, prevented: 0 }
    }
    if (!hit || amount > hit.amount) return
    offers.push({ action: a, terms, left: hit.amount - amount })
  }
  if (hit) return { skip, offers, hit }
}

// Grip size is public. Only the Runner can forecast from card costs. The firing instruction
// supplies the condition, and the printed cost is independent of discounts.
export function damageRisk(v: View, remaining: number, oddEnds: boolean) {
  if (!remaining) return
  const grip = v.runner.hand
  if (remaining > grip.length) return 'flatline'
  if (v.side !== 'runner' || !oddEnds || !v.run || grip.some(c => !c.id)) return
  const odd = grip.filter(c => (cards[c.id!].cost ?? 0) % 2).length
  if (odd) return odd === grip.length ? 'end' : 'possible'
}
