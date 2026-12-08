import { cardHints } from '../registry.ts'
import type { Server, View } from '../types.ts'
import { counters, remote } from './shared.ts'

export function afterRunIncome(id: string, s: Server) {
  const income = cardHints[id]?.runIncome
  return (income?.after ?? 0) + (income?.perIce ?? 0) * s.ice.length
}

export function publicRunCredits(v: View, s: Server) {
  let total = v.corp.badPub ?? 0
  for (const t of v.rig)
    if (
      t.id === 'penumbral_toolkit' ||
      t.id === 'trickster_taka' ||
      t.id === 'mantle' ||
      (t.id === 'cezve' && !remote(s))
    )
      total += counters(t, 'credit')
  return total
}
