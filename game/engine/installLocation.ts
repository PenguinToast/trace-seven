import type { Action } from '../types.ts'

// Mixed install menus have two different destinations. Only the wire
// key (also used by the install cost and choice identity) encodes both.
const prefix = 'host/'
export const installHostUid = (key?: string) => key?.startsWith(prefix) ? key.slice(prefix.length) : undefined

// New offers quote each layer count, including keeping everything.
// Split install/rez allowances have no price until the Corp allocates them.
export function installCostAfter(plan: NonNullable<Action['serverInstall']>, removed: number, layers?: number) {
  if (plan.zone !== 'ice') return plan.cost
  if (plan.costsByRemoval) return plan.costsByRemoval[removed]
  // Offers from older servers contain only the initial price and an optional floor.
  const { cost, emptyCost } = plan
  if (cost === undefined) return
  return removed === layers && emptyCost !== undefined ? emptyCost : Math.max(emptyCost ?? 0, cost - removed)
}
