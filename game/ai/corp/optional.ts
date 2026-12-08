import type { CardHints } from '../../engine/api.ts'
import type { Context } from '../context.ts'
import { iceFee } from '../encounters.ts'
import { isAgenda, plan, type Plan, skip } from '../shared.ts'
import { scoringDefense } from './defense.ts'

export function corpOptional(x: Context, effect: NonNullable<CardHints['optional']>): Plan | undefined {
  if (effect.kind === 'drain') {
    // Temporary run credits and hosted credits can't be drained.
    const loss = Math.min(effect.amount, x.v.runner.credits)
    return loss ? plan(5, 'Drain the Runner’s pool before they can pay to break the ice.') : skip
  }
  if (effect.kind !== 'rezIce') return
  const s = x.server(x.v.run?.server)
  if (!s) return skip
  const ready = s.ice.filter(t => !t.rezzed).slice(0, effect.count)
  if (!ready.length) return skip

  // The derez applies to the whole server. If we rez just one new
  // layer, an existing defense can also go offline at turn end.
  const active = s.ice.filter(t => t.rezzed)
  const fees = ready.reduce((n, t) => n + iceFee(x, t, s), 0)
  const risk = x.strategy.breach(s)
  if (risk?.hit === 0 && !s.root.length && !(s.id === 'hq' && x.strategy.hqIncome)) return skip
  if (active.length) {
    // Account for bypasses and a possible mid-run breaker search
    // before trusting an already rezzed stop.
    if (scoringDefense(x, { ...s, ice: active }, 0).stop) return skip
    if (ready.length < effect.count && fees <= x.v.corp.credits && !risk?.win && !s.root.some(isAgenda))
      return skip
  }
  return plan(5, 'Use the counter to bring ice online for this run without paying its rez cost.')
}
