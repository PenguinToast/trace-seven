import { cardHints } from '../../registry.ts'
import type { Player } from '../../types.ts'
import type { Context } from '../context.ts'

export const esa = 'esa_afontov_eco_insurrectionist'
export const padma = 'captain_padma_isbister_intrepid_explorer'
export const canRecharge = (x: Context) => x.v.heist?.job === 'hq' && x.v.runner.identity.id === padma

// Damage resolves after the card leaves the grip, before Esa can draw.
export function coreCost(id: string) {
  const cost = cardHints[id]
  return cost?.access?.coreDamage ?? cost?.extraClicks?.coreDamage ?? cost?.selfCore ?? 0
}

export function sufferedCore(r: Player) {
  return Math.max(0, 5 + (r.handSizeSources?.reduce((n, source) => n + source.amount, 0) ?? 0) - r.handSize)
}

export function lethalCore(r: Player, id: string, fromGrip: boolean) {
  const damage = coreCost(id)
  return !!damage && r.hand.length - Number(fromGrip) < damage
}

export function delayCore(x: Context, id: string) {
  const damage = coreCost(id)
  if (!x.hard || !damage || (cardHints[id]?.handLimit ?? 0) >= damage) return false
  const r = x.v.runner
  if (r.handSize < damage) return true
  return r.identity.id === esa && !!x.m.usedTools?.includes(r.identity.uid)
}
