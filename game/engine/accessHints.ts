import { cards } from '../catalog.ts'
import type { Face, Server, View } from '../types.ts'

// Serializable public estimates for ordinary central runs. Actual breaches
// resolve the card's rules, including optional costs and run-specific flags.
export type AccessHint = {
  server?: 'hq' | 'rd'
  cards: number | { counter: 'virus' | 'power'; max?: number }
  when?: 'uniced' | 'marked' | 'tagged' | 'hosting' | 'source' | 'multiaccess'
  once?: true
  cost?: number
  /** Public play costs and restrictions for events that start the run. */
  coreDamage?: number
  discountPerIce?: number
  requiresUntagged?: true
}

export function projectedAccesses(v: View, s: Server, hints: Partial<Record<string, { access?: AccessHint }>>, base: number) {
  const live = v.run?.server === s.id
  const source = live ? v.runSource : undefined
  const visible: Face[] = [...v.rig]
  if (!v.runner.identity.suppressed) visible.push(v.runner.identity)
  if (source && cards[source.id]?.type === 'event') visible.push(source)
  let count = base, bestSource = 0, multi = 0
  for (const f of visible) {
    const hint = f.id && hints[f.id]?.access
    if (!hint || (hint.server && hint.server !== s.id)) continue
    if (hint.once && live && f.turnLimits?.[0]?.used) continue
    if (hint.cost && v.runner.credits < hint.cost) continue
    if (hint.when === 'uniced' && s.ice.length) continue
    if (hint.when === 'marked' && !s.marked) continue
    if (hint.when === 'tagged' && !v.runner.tags) continue
    if (hint.when === 'hosting' && !f.hosted?.length) continue
    const n = typeof hint.cards === 'number' ? hint.cards :
      Math.min(hint.cards.max ?? Infinity, f.counters?.[hint.cards.counter] ?? 0)
    // Only one card can start the run. Before it starts, consider the
    // strongest visible option. A declared event replaces that choice.
    if (hint.when === 'source') {
      if (!live || source?.uid === f.uid) bestSource = Math.max(bestSource, n)
    } else if (hint.when === 'multiaccess') multi = Math.max(multi, n)
    else count += n
  }
  count += bestSource
  return count > 1 ? count + multi : count
}
