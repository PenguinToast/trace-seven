import { cards } from '../../catalog.ts'
import type { Context } from '../context.ts'
import { supports } from '../encounters.ts'

// Estimate how often a facedown layer could be rezzed against a gap in
// this rig. With a candidate breaker, count only gaps it would cover.
// Actual installations need not be a random sample of the remaining ice.
export function uncoveredIceShare(x: Context, rezBudget: number, breaker?: string) {
  const opponent = x.opponent
  if (!opponent?.list) return
  let total = 0, uncovered = 0
  for (const id in opponent.list) {
    const card = cards[id]
    if (card.type !== 'ice') continue
    const copies = opponent.possible(id)
    if (!copies) continue
    total += copies
    if ((card.cost ?? 0) > rezBudget) continue
    const ice = { uid: '', id }
    if (breaker && !supports(breaker, ice)) continue
    if (!x.breakers.some(b => supports(b.id!, ice))) uncovered += copies
  }
  return total ? uncovered / total : 0
}
