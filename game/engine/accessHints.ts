import { cards } from '../catalog.ts'
import type { Face, Server, View } from '../types.ts'

// Serializable public estimates for ordinary central runs. Actual breaches
// resolve the card's rules, including optional costs and run-specific flags.
export type AccessHint = {
  server?: 'hq' | 'rd'
  cards: number | 'unusedMemory' | { counter: 'virus' | 'power'; max?: number; divisor?: number }
  when?: 'uniced' | 'marked' | 'tagged' | 'hosting' | 'source' | 'multiaccess' | 'growing'
  once?: true
  cost?: number
  /** Public play costs and restrictions for events that start the run. */
  coreDamage?: number
  discountPerIce?: number
  requiresUntagged?: true
}

type PlannedRun = { via: string; credits: number; usable(id: string): boolean }

export function projectedAccesses(
  v: View, s: Server, hints: Partial<Record<string, { access?: AccessHint }>>, base: number, plan?: PlannedRun,
) {
  const via = plan?.via
  const live = v.run?.server === s.id
  const source = live ? v.runSource : undefined
  const visible: Face[] = [...v.rig]
  if (!v.runner.identity.suppressed) visible.push(v.runner.identity)
  if (source && cards[source.id]?.type === 'event') visible.push(source)
  if (!live && via && cards[via]?.type === 'event') visible.push({ uid: '', id: via })
  let count = base, bestSource = 0, multi = 0
  for (const f of visible) {
    const hint = f.id && hints[f.id]?.access
    if (!hint || (hint.server && hint.server !== s.id)) continue
    if (f.suppressed || f.facedown || (plan && !plan.usable(f.id!))) continue
    if (hint.once && (live || plan) && f.turnLimits?.[0]?.used) continue
    if (hint.cost && (plan?.credits ?? v.runner.credits) < hint.cost) continue
    if (hint.when === 'uniced' && s.ice.length) continue
    if (hint.when === 'marked' && !s.marked) continue
    if (hint.when === 'tagged' && !v.runner.tags) continue
    if (hint.when === 'hosting' && !f.hosted?.length) continue
    // Medium and Nerve Agent gain one counter on success and can
    // then use all but one. Before success this is their current stock.
    const n = hint.cards === 'unusedMemory' ? Math.min(4, Math.max(0, (v.runner.maxMemory ?? 4) - (v.runner.memory ?? 0))) :
      typeof hint.cards === 'number' ? hint.cards :
      Math.min(hint.cards.max ?? Infinity, Math.floor((f.counters?.[hint.cards.counter] ?? 0) / (hint.cards.divisor ?? 1)))
    // Only one card can start the run. Before it starts, consider the
    // strongest visible option. A declared event replaces that choice.
    if (hint.when === 'source') {
      // A proposed basic run (via === '') cannot borrow Conduit's counters.
      if (live ? source?.uid === f.uid : via === undefined || via === f.id) bestSource = Math.max(bestSource, n)
    } else if (hint.when === 'multiaccess') multi = Math.max(multi, n)
    else count += n
  }
  count += bestSource
  return count > 1 ? count + multi : count
}
