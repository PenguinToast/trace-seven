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

// Only the Runner can forecast from the grip. The firing instruction
// supplies the condition, and the printed cost is independent of discounts.
export function damageRisk(v: View, remaining: number, oddEnds: boolean) {
  if (!remaining || v.side !== 'runner') return
  const grip = v.runner.hand
  if (remaining > grip.length) return 'flatline'
  if (!oddEnds || !v.run || grip.some(c => !c.id)) return
  const odd = grip.filter(c => (cards[c.id!].cost ?? 0) % 2).length
  if (odd) return odd === grip.length ? 'end' : 'possible'
}
