import { cardHints } from '../../registry.ts'
import type { Player } from '../../types.ts'
import type { Context } from '../context.ts'

export const esa = 'esa_afontov_eco_insurrectionist'
export const padma = 'captain_padma_isbister_intrepid_explorer'
export const canRecharge = (x: Context) => x.v.heist?.job === 'hq' && x.v.runner.identity.id === padma

// Damage resolves after the card leaves the grip, before Esa can draw.
const otherCoreCosts: Record<string, number> = {
  begemot: 1, ghosttongue: 1, marrow: 1,
  zenit_chip_jz_2mj: 1, running_hot: 1,
}

export function coreCost(id: string) {
  return cardHints[id]?.access?.coreDamage ?? cardHints[id]?.extraClicks?.coreDamage ?? otherCoreCosts[id] ?? 0
}

export function lethalCore(r: Player, id: string, fromGrip: boolean) {
  const damage = coreCost(id)
  return !!damage && r.hand.length - Number(fromGrip) < damage
}

export function delayCore(x: Context, id: string) {
  const damage = coreCost(id)
  if (!x.hard || !damage || id === 'marrow') return false
  const r = x.v.runner
  if (r.handSize < damage) return true
  return r.identity.id === esa && !!x.m.usedTools?.includes(r.identity.uid)
}
