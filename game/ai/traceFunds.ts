import { cardHints } from '../registry.ts'
import type { View } from '../types.ts'
import { counters, spec, visitRig } from './shared.ts'

// Forecast only from installed, active cards. At the actual bid the menu
// gives our exact limit and the trace supplies both modified strengths.
export function traceFunds(v: View, before = false) {
  const identity = v.runner.identity
  let link = identity.id === 'hoshiko_shiro_untold_protagonist' && identity.face ? 1 : spec(identity)?.link ?? 0
  let runner = v.run?.credits ?? 0, traceOnly = 0
  visitRig(v, f => {
    if (f.suppressed || f.facedown) return
    const h = cardHints[f.id!]
    link += h?.linkBonus ?? 0
    if (before) runner += h?.beforeTraceIncome ?? 0
    if (h?.tracePool) traceOnly += counters(f, 'credit')
    else if (v.run && (f.id === 'ghost_runner' || f.id === 'mantle' || h?.runCredit === 'any'))
      runner += counters(f, 'credit')
  })
  const identityCard = v.corp.identity
  let corp = cardHints[identityCard.id!]?.tracePool && !identityCard.suppressed ? counters(identityCard, 'credit') : 0
  for (const s of v.servers) for (const f of s.root)
    if (f.rezzed && !f.suppressed && cardHints[f.id!]?.tracePool)
      corp += counters(f, 'credit')
  return { link, runner: runner + traceOnly, traceOnly, corp }
}

// Automatic funding spends the temporary run purse first. Only
// trace-only credits reduce the bill to the shared run and bank funds.
export function tracePrice(bid: number, purse: number, traceOnly: number) {
  return bid - Math.min(traceOnly, Math.max(0, bid - purse))
}
