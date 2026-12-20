import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { BreakPool } from '../breakDiscounts.ts'
import { fundBreak } from '../breakerPayments.ts'
import type { Context } from '../context.ts'
import { encounterFee, firstEncounter, iceEffects, iceFee, openIce, planBreak, subDanger } from '../encounters.ts'
import { icePool, opensRoute } from './ice.ts'

// How often could a single unseen layer defeat the planned attack?
// Reserve all resources committed to known ice first. For two hidden
// layers this misses pairs that only stop us when rezzed together.
// Using marginals keeps the cost linear in the number of ice designs.
export function remoteStopRisk(x: Context, site: Server, layers: Face[], via: string,
    bank: number, clicks: number, pool: BreakPool, breakerBank: number) {
  if (!layers.length || layers.length > 2 || !x.opponent?.list) return
  const prints = icePool(x)
  const v = x.v, hint = cardHints[via]
  const multiplier = !v.runSource && hint?.increaseRunRez === 'double' ? 2 : 1
  const extra = v.runSource ? 0 : hint?.iceRezModifier?.amount ?? 0
  const stops = (layer: Face, id: string) => {
    const candidate = { ...layer, id }
    if (cardHints[id]?.forfeitToRez && !v.corp.scored.length ||
        multiplier * iceFee(x, candidate, site) + extra > v.corp.credits) return false
    const ice = layer.uid === site.ice.at(-1)?.uid ? firstEncounter(x, candidate) : candidate
    if (opensRoute(x, ice, site)) return false
    const available = bank - encounterFee(ice)
    if (available < 0) return true
    const rows = iceEffects(ice, site, v)
    if (!rows.some(fx => subDanger(fx) >= 12 || fx?.damage)) return false
    const quote = planBreak(x, ice, site, via, pool)
    if (quote.cost <= available) return false
    if (breakerBank || ice.hosted?.length) {
      const paid = fundBreak(x, ice, site, via, quote.cost, breakerBank)
      if (paid && paid.pool <= available) return false
    }
    // An emergency install, Adam's directive and bioroid clicks all
    // depend on what will still be available when the ice is revealed.
    const alternative = openIce(x, ice, site, clicks, available, {
      ...pool, usedCrew: pool.usedCrew?.slice(),
    })
    return !alternative || alternative.damage > pool.grip
  }
  let total = 0, outer = 0, inner = 0, both = 0
  for (const [id, copies] of prints) {
    const a = stops(layers[0], id)
    const b = layers.length === 2 && stops(layers[1], id)
    total += copies
    if (a) outer += copies
    if (b) inner += copies
    if (a && b) both += copies
  }
  if (total < layers.length) return
  // Inclusion-exclusion. A physical copy that stops either run
  // cannot occupy both slots in a single deal.
  return layers.length === 1 ? outer / total :
    (outer + inner) / total - (outer * inner - both) / (total * (total - 1))
}
