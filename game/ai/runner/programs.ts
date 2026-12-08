import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, spec } from '../shared.ts'

function programDiscount(v: View, available = true) {
  let discount = 0
  for (const f of v.rig) {
    if (f.suppressed || (available && f.turnLimits?.[0]?.used)) continue
    discount += cardHints[f.id!]?.firstProgramDiscount ?? 0
  }
  return discount
}

export function spentIncome(f: Face) {
  return !!cardHints[f.id!]?.powerIncome && !counters(f, 'power') && !f.hosted?.length
}

export function programFits(v: View, id: string) {
  let free = (v.runner.maxMemory ?? 4) - (v.runner.memory ?? 0)
  const need = cards[id].memory ?? 0
  if (need > free)
    for (const f of v.rig) if (spentIncome(f)) free += spec(f).memory ?? 0
  return need <= free
}

export function canRefreshIncome(v: View, id: string) {
  return !!cardHints[id]?.powerIncome && !v.rig.some(f => f.id === id && !spentIncome(f))
}

export function programPrice(v: View, id: string) {
  return Math.max(0, (cards[id].cost ?? 0) - programDiscount(v))
}

// Copies stack, but a second credit of discount saves nothing on a
// one-credit program. Count only programs still within reach.
export function worthProgramDiscount(x: Context, id: string) {
  const { v } = x, r = v.runner
  const saving = x.opponent?.list && cardHints[id]?.firstProgramDiscount
  if (!saving || r.deck < 4) return false
  const current = programDiscount(v, false)
  const savings = (key: string) => cards[key]?.type === 'program'
    ? Math.min(saving, Math.max(0, (cards[key].cost ?? 0) - current)) : 0
  let total = 0
  for (const f of r.hand) total += savings(f.id!)
  for (const f of v.rig)
    if (cardHints[f.id!]?.batchPrograms)
      for (const t of f.hosted ?? []) if (t.hostedState === 'held') total += savings(t.id!)
  const remaining = remainingDeck(v)
  if (remaining) for (const key in remaining) total += remaining[key] * savings(key)
  return total > (cards[id].cost ?? 0)
}
