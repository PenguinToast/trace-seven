import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, View } from '../../types.ts'
import type { Context } from '../context.ts'
import { remainingDeck } from '../remaining.ts'
import { counters, spec } from '../shared.ts'

const tool = (type?: string) => type === 'hardware' || type === 'program'
function installedThisTurn(v: View, toolsOnly = false) {
  if (v.rig.some(t => t.installedThisTurn && (!toolsOnly || tool(spec(t)?.type)))) return true
  // Include an earlier copy that already left the rig.
  for (let i = (v.events?.length ?? 0) - 1; i >= 0; i--) {
    const e = v.events![i]
    if (e.kind === 'turn') break
    if (e.kind === 'install' && e.side === 'runner' && (!toolsOnly || tool(cards[e.id!]?.type))) return true
  }
  return false
}

export function installPair(v: View) {
  const id = v.runner.identity
  return !!(!id.suppressed && cardHints[id.id!]?.installPair && !installedThisTurn(v))
}

function toolDiscount(v: View, available = true) {
  const id = v.runner.identity
  const amount = id.suppressed ? 0 : cardHints[id.id!]?.firstToolDiscount ?? 0
  return amount && available && installedThisTurn(v, true) ? 0 : amount
}

function programDiscount(v: View, available = true) {
  let discount = toolDiscount(v, available)
  for (const f of v.rig) {
    if (f.suppressed || (available && f.turnLimits?.[0]?.used)) continue
    discount += cardHints[f.id!]?.firstProgramDiscount ?? cardHints[f.id!]?.programDiscount ?? 0
  }
  return discount
}

export function spentIncome(f: Face) {
  return !!cardHints[f.id!]?.powerIncome && !counters(f, 'power') && !f.hosted?.length
}

export function programFits(v: View, id: string, freed = 0) {
  let free = (v.runner.maxMemory ?? 4) - Math.max(0, (v.runner.memory ?? 0) - freed)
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

export function installPrice(v: View, id: string) {
  const card = cards[id]
  if (card.type === 'program') return programPrice(v, id)
  return Math.max(0, (card.cost ?? 0) - (card.type === 'hardware' ? toolDiscount(v) : 0))
}

// Copies stack, but a second credit of discount saves nothing on a
// one-credit program. Count only programs still within reach.
export function worthProgramDiscount(x: Context, id: string) {
  const { v } = x, r = v.runner
  const saving = x.opponent?.list && (cardHints[id]?.firstProgramDiscount ?? cardHints[id]?.programDiscount)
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
