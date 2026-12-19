import { cardHints } from '../../registry.ts'
import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { plan, type Plan, spec } from '../shared.ts'
import { clicksToClear, stealFee, tagDamage, type StealBudget } from './targets.ts'

const tagDiscounts = Object.keys(cardHints).filter(id => cardHints[id]?.advancement === 'discountPerTag')

export function tagThreat(x: Context, tags: number) {
  const scout = x.opponent
  return !!(tagDamage(x, tags) || scout?.tagPlan ||
    tagDiscounts.some(id => scout?.possible(id) || x.roots.some(f => f.id === id)))
}

// Apply the same tag decision when planning an access and when its
// offer resolves. Temporary credits can cover the steal, not the clear.
export function canClear(x: Context, budget?: StealBudget) {
  const { runner: r, run } = x.v
  const reserve = Math.max(0, stealFee(x) - (budget?.runCredits ?? run?.credits ?? 0))
  return clicksToClear((r.tags ?? 0) + 1, (budget?.credits ?? r.credits) - reserve) <= (budget?.clicks ?? r.clicks)
}

export function acceptTag(x: Context, budget?: StealBudget) {
  return canClear(x, budget) || (x.runnerStyle().tags && !tagThreat(x, (x.v.runner.tags ?? 0) + 1))
}

export function openTagDefense(x: Context, a: Action): Plan | undefined {
  if (a.kind !== 'remove-tag' || !x.opponent?.list) return
  const { rig, runner: r } = x.v
  const tags = r.tags ?? 0
  // Even a partial clear can switch off Boom! or reduce damage per tag.
  if (tags > 1 && (x.opponent.possible('boom') || x.opponent.possible('high_profile_target') ||
      x.opponent.possible('traffic_accident')) && tagDamage(x, tags) > r.hand.length &&
      tagDamage(x, Math.max(1, tags - r.clicks)) <= r.hand.length)
    return plan(17, 'Clear tags before the Corp can use them.')
  if (tagThreat(x, tags)) return
  // Partial payment leaves resources just as vulnerable. Give income
  // cards a chance to fund the whole clear before spending their cost.
  if (tags > 1 && clicksToClear(tags, r.credits) > r.clicks)
    return plan(2, 'Fund the full clear before spending credits to remove one tag.')
  // Keep tag engines on their own timing. Other decks still need a clean
  // window to install resources or play an event requiring no tags.
  if (x.runnerStyle().tags || rig.some(t => spec(t)?.type === 'resource') ||
      r.hand.some(t => spec(t)?.type === 'resource' || cardHints[t.id!]?.access?.requiresUntagged)) return
  return plan(1, 'Keep the credits for a run while no resource is at risk.')
}
