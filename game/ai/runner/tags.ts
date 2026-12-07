import { cardHints } from '../../registry.ts'
import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { plan, type Plan, spec } from '../shared.ts'
import { clicksToClear, tagDamage } from './targets.ts'

const tagDiscounts = Object.keys(cardHints).filter(id => cardHints[id]?.advancement === 'discountPerTag')

export function openTagDefense(x: Context, a: Action): Plan | undefined {
  if (a.kind !== 'remove-tag' || !x.opponent?.list) return
  const { rig, runner: r } = x.v
  const tags = r.tags ?? 0
  const { possible } = x.opponent
  if (x.opponent.tagPlan || tagDamage(x, tags) || tagDiscounts.some(id => possible(id) || x.roots.some(f => f.id === id))) return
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
