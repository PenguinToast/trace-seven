import type { Game } from './api.ts'
import { ruleIndex } from './ruleIndex.ts'

// Only renew a declined draw or tag removal if the newly funded threat
// is one this response could address.
export function newlyFundedDamage(g: Game, before: number, canDraw: boolean) {
  if (!g.corp.clicks || !g.corp.hand.length || g.corp.credits <= before) return false
  return ruleIndex().damageOperations.some(({ cost, applies, requiresTag, preventCost }) =>
    before < cost && cost <= g.corp.credits &&
    (requiresTag ? g.runner.tags > 0 : canDraw) && applies(g) &&
    (!preventCost || g.money('runner') < preventCost))
}

// There is no paid window during the operation itself.
export function damageShortfall(g: Game) {
  if (g.active !== 'corp' || !g.corp.clicks || !g.corp.hand.length || g.flags.freezePool || g.flags.noSpend)
    return 0
  let price = 0
  for (const { cost, applies, preventCost, requiresTag } of ruleIndex().damageOperations) {
    if (preventCost && cost <= g.corp.credits && (!requiresTag || g.runner.tags) && applies(g))
      price = Math.max(price, preventCost)
  }
  return price ? Math.max(0, price - g.money('runner')) : 0
}
