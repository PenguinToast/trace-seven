import { cardHints } from '../registry.ts'
import type { Face } from '../types.ts'
import type { Context } from './context.ts'
import type { Budget, Move } from './search.ts'
import { counters, spec } from './shared.ts'

export function budget({ v }: Context): Budget {
  const p = v[v.side]
  return { clicks: p.clicks, credits: p.credits, grip: p.hand.length, drawn: 0 }
}

export function payout({ v }: Context, f: Face, grip = v.runner.hand.length) {
  const h = cardHints[f.id!]
  const titles = h?.incomePerScoredTitle ? new Set(v.corp.scored.map(t => spec(t)?.title)).size : 0
  const hand = h?.incomeFromGrip === 'subtract' ? -grip : h?.incomeFromGrip ? grip : 0
  return (h?.refill?.credits ?? 0) + hand + titles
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

export function resources<S extends Budget & { forfeited?: string[] }>(x: Context, runnerGrip?: (s: S) => number): Move<S>[] {
  const { v } = x, p = v[v.side]
  const moves: Move<S>[] = []
  for (const f of p.hand) {
    const hint = cardHints[f.id!]
    if (!(hint?.refill || hint?.gainClicks || hint?.incomeFromGrip || hint?.setCredits) || hint.firstAction || hint.optionalRun ||
        spec(f).subtypes.includes('terminal')) continue
    const { action, clicks, cost } = quote(x, f)
    if (!action && (hint.conditionalPlay || p.clicks >= clicks && p.credits >= cost)) continue
    const { draw = 0, loseClick } = hint.refill ?? {}
    const credits = payout(x, f)
    const gain = hint.gainClicks === 'stolenAgendas' ? v.runner.scored.length : hint.gainClicks ?? 0
    if (credits - cost <= clicks && gain <= clicks && (!draw || v.side === 'corp') && !hint.setCredits &&
        !(runnerGrip && hint.incomeFromGrip === 'subtract')) continue
    moves.push({ action, source: f.uid, label: f.id!, step(s) {
      if (s.credits < cost || s.clicks < clicks || !s.grip) return
      if (hint.setCredits && hint.setCredits <= s.credits) return
      const drawn = Math.min(draw, p.deck - s.drawn)
      if (drawn < draw && v.side === 'corp') return
      const gross = hint.incomeFromGrip && runnerGrip ? payout(x, f, runnerGrip(s))
        : credits - (hint.incomePerScoredTitle ? s.forfeited?.length ?? 0 : 0)
      return { ...s, clicks: Math.max(0, s.clicks - clicks + gain - Number(!!loseClick)),
        credits: hint.setCredits ?? s.credits - cost + gross, grip: s.grip - 1 + drawn, drawn: s.drawn + drawn }
    } })
  }
  if (v.side === 'corp') for (const f of [...x.roots, ...v.corp.scored]) {
    const income = cardHints[f.id!]?.economyAction
    const scored = v.corp.scored.includes(f)
    if (!income || !f.rezzed && !scored || f.suppressed) continue
    const action = v.actions.find(a => a.card === f.uid && a.kind === 'ability' && !a.secondary)
    if (!action) continue
    const credits = income.fromCounters ? Math.min(income.credits, counters(f, 'credit')) : income.credits
    moves.push({ action, label: f.id!, source: income.fromCounters || scored && !income.repeat ? f.uid : undefined,
      step: s => s.forfeited?.includes(f.uid) ? undefined : ({ ...s, clicks: s.clicks - income.clicks, credits: s.credits + credits }) })
  }
  const action = v.actions.find(a => a.kind === 'credit')
  if (action) moves.push({ label: 'credit', action,
    step: s => ({ ...s, clicks: s.clicks - 1, credits: s.credits + 1 }) })
  return moves
}
