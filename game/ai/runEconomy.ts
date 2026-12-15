import { cardHints } from '../registry.ts'
import type { Server, View } from '../types.ts'
import { counters, remote } from './shared.ts'

export function afterRunIncome(id: string, s: Server) {
  const income = cardHints[id]?.runIncome
  return (income?.after ?? 0) + (income?.perIce ?? 0) * s.ice.length
}

// Upper bound for a turn that includes a run event.
export function extraRunnerClicks(rig: View['rig']) {
  let total = 0
  for (const f of rig) {
    if (!f.id || f.facedown || f.suppressed) continue
    const hint = cardHints[f.id]
    total += (hint?.extraClicks?.clicks ?? 0) + (hint?.firstRunEventRefund ?? 0)
  }
  return total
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

// Bank reachable before the next contest. Each cash-out replaces one
// basic credit. Start-of-turn income and clickless abilities consume none.
export function contestBank(v: View, spare: number) {
  if (spare < 0) return -Infinity
  let bank = v.runner.credits + spare
  const cash: number[] = []
  for (const f of v.rig) {
    if (f.facedown || f.suppressed) continue
    const hint = cardHints[f.id!]
    if (hint?.powerIncome) bank += counters(f, 'power') * hint.powerIncome.gain
    if (hint?.startPayout && v.active === 'corp') bank += Math.min(counters(f, 'credit'), hint.startPayout)
    if (hint?.virus?.cashPerCounter) {
      const n = counters(f, 'virus') + (v.active === 'corp' ? hint.virus.growth ?? 0 : 0)
      if (n) cash.push(n * hint.virus.cashPerCounter - 1)
    }
  }
  return bank + cash.sort((a, b) => b - a).slice(0, spare).reduce((a, b) => a + b, 0)
}
