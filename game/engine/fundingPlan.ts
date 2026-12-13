import type { Funding, FundingPlan } from '../types.ts'

// All commitments before the current offer are fixed, including zero.
export function validFundingPlan({ cost, sources }: Funding, plan: FundingPlan) {
  let index = 0, left = cost
  for (const source of sources) {
    if (source.assigned !== undefined) {
      left -= source.assigned
      continue
    }
    const part = plan[index++]
    if (!part || part.source !== (source.uid ?? source.kind) || !Number.isSafeInteger(part.amount) ||
        part.amount < 0 || part.amount > source.total) return false
    left -= part.amount
  }
  return index === plan.length && left === 0
}
