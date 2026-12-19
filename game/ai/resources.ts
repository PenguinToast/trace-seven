import { cardHints } from '../registry.ts'
import type { Face } from '../types.ts'
import type { Context } from './context.ts'
import type { Budget, Move } from './search.ts'
import { counters, spec } from './shared.ts'

export function budget({ v }: Context): Budget {
  const p = v[v.side]
  return { clicks: p.clicks, credits: p.credits, grip: p.hand.length, drawn: 0 }
}

// The engine prices the live offer. A future play unlocked by earning
// money/clicks has no offer yet, so estimate its printed cost and recheck.
export function quote({ v }: Context, f: Face) {
  const action = v.actions.find(a => a.kind === 'play' && a.card === f.uid && !a.secondary && !a.earlyAnswer)
  const card = spec(f)
  const extra = card.subtypes.includes('double') ? 1 : card.subtypes.includes('triple') ? 2 :
    cardHints[f.id!]?.extraPlayClicks ?? 0
  return { action, clicks: action ? action.clickCost ?? 1 : 1 + extra,
    cost: action?.creditCost ?? card.cost ?? 0 }
}

export function resources<S extends Budget>(x: Context, runnerGrip?: (s: S) => number): Move<S>[] {
  const { v } = x, p = v[v.side]
  const moves: Move<S>[] = []
  for (const f of p.hand) {
    const hint = cardHints[f.id!]
    if (!(hint?.refill || hint?.gainClicks || hint?.incomeFromGrip) || hint.firstAction || hint.optionalRun ||
        spec(f).subtypes.includes('terminal')) continue
    const { action, clicks, cost } = quote(x, f)
    if (!action && (hint.conditionalPlay || p.clicks >= clicks && p.credits >= cost)) continue
    const { credits = hint.incomeFromGrip ? v.runner.hand.length : 0, draw = 0, loseClick } = hint.refill ?? {}
    const gain = hint.gainClicks === 'stolenAgendas' ? v.runner.scored.length : hint.gainClicks ?? 0
    if (credits - cost <= clicks && gain <= clicks && (!draw || v.side === 'corp')) continue
    moves.push({ action, source: f.uid, label: f.id!, step(s) {
      if (s.credits < cost || s.clicks < clicks || !s.grip) return
      const drawn = Math.min(draw, p.deck - s.drawn)
      if (drawn < draw && v.side === 'corp') return
      const gross = hint.incomeFromGrip && runnerGrip ? runnerGrip(s) : credits
      return { ...s, clicks: Math.max(0, s.clicks - clicks + gain - Number(!!loseClick)),
        credits: s.credits - cost + gross, grip: s.grip - 1 + drawn, drawn: s.drawn + drawn }
    } })
  }
  if (v.side === 'corp') for (const f of x.roots) {
    const income = cardHints[f.id!]?.economyAction
    if (!income || !f.rezzed || f.suppressed) continue
    const action = v.actions.find(a => a.card === f.uid && a.kind === 'ability' && !a.secondary)
    if (!action) continue
    const credits = income.fromCounters ? Math.min(income.credits, counters(f, 'credit')) : income.credits
    moves.push({ action, label: f.id!, source: income.fromCounters ? f.uid : undefined,
      step: s => ({ ...s, clicks: s.clicks - income.clicks, credits: s.credits + credits }) })
  }
  const action = v.actions.find(a => a.kind === 'credit')
  if (action) moves.push({ label: 'credit', action,
    step: s => ({ ...s, clicks: s.clicks - 1, credits: s.credits + 1 }) })
  return moves
}
