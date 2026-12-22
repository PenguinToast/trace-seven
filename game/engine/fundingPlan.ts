import { nativePayments } from './native.ts'
import { nativePlan } from './nativePayments.ts'
import type { Funding, FundingPlan } from '../types.ts'

// A submitted split names accounts, not display rows. Preserve the saved
// payment sequence and all prior commitments, including zero.
export function orderedFundingPlan({ cost, sources }: Funding, plan: FundingPlan): FundingPlan | undefined {
  if (nativePayments) return nativePlan(cost, sources, plan)
  const entries = new Map<string, FundingPlan[number]>()
  for (const part of plan) {
    if (!part || entries.has(part.source)) return
    entries.set(part.source, part)
  }
  const ordered: FundingPlan = []
  let left = cost
  for (const source of sources) {
    if (source.assigned !== undefined) {
      left -= source.assigned
      continue
    }
    const part = entries.get(source.uid ?? source.kind)
    if (!part || !Number.isSafeInteger(part.amount) || part.amount < 0 || part.amount > source.total) return
    entries.delete(part.source)
    ordered.push(part)
    left -= part.amount
  }
  if (!entries.size && left === 0) return ordered
}
