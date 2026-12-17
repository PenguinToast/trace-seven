import type { Context } from './context.ts'
import { assessRemote } from './remoteBelief.ts'
import { centralExposure, splitDanger } from './corp/centralAccess.ts'
import { deepDive } from './corp/splitRuns.ts'
import { scoreReserve, scoringPosition } from './corp/scoring.ts'
import { canRecover, possibleStealThreat, successHitRisk } from './runner/targets.ts'
import type { ScoringForecast } from './corp/horizon.ts'
import type { NextWindow } from './corp/nextWindow.ts'
import type { Pick } from './shared.ts'

// Offline inspection only. Keep the original menu grades and subsequent
// decisions separately: a sequence can change the best action without
// changing its tactical score. Never persist these seat-private estimates.
export type Judgment = {
  menu: Pick[]
  scoring: ScoringForecast[]
  nextScore: NextWindow[]
  decisions: { rule: string; pick: Pick }[]
}

export function record(review: Judgment | undefined, rule: string, pick: Pick): Pick {
  if (review && review.decisions.at(-1)?.pick !== pick) review.decisions.push({ rule, pick })
  return pick
}

// Estimates before selection. Disagreement with a menu grade can be
// informative: a safe steal may still leave both later attacks unfunded.
export function evidence(x: Context) {
  const view = x.v
  const o = x.opponent
  const remotes = o?.list && view.side === 'runner' ? x.v.servers.slice(3)
    .filter(s => s.root.some(f => !f.id))
    .map(s => ({ server: s.id, ...assessRemote(x.v, s, x.m.seen, o) })) : []
  const centrals = o?.list && view.side === 'corp' && view.active === 'corp' ? {
    hq: centralExposure(x, 'hq'), rd: centralExposure(x, 'rd'), split: splitDanger(x), dive: deepDive(x),
  } : undefined
  const { hand, credits, clicks } = x.v.runner
  const responses = o?.list && view.side === 'runner' ? {
    lethalOnSuccess: successHitRisk(x, hand.length, credits),
    lethalAfterSteal: successHitRisk(x, hand.length, credits, possibleStealThreat(x)),
    canRecover: canRecover(x, hand.length, credits, clicks),
  } : undefined
  const history = o?.list && view.side === 'corp' ? {
    stalledTurns: x.m.hqFlood?.count ?? 0, lostRooms: x.m.lostRooms ?? [],
  } : undefined
  const reserve = centrals && view.phase === 'action' ? scoreReserve(x, scoringPosition(x)) : undefined
  return { remotes, centrals, responses, history, reserve }
}
