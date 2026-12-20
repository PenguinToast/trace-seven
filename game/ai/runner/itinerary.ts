import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { completedVisits } from '../intent.ts'
import type { Proof } from '../replySearch.ts'
import type { Pick } from '../shared.ts'

type Payoff = { server: string; visits: number; win: number; payoff: number }
export type Step = {
  label: string
  resource?: string
  offer?: { action: Action } & Partial<Pick>
  access?: Payoff
}
export type Scope = {
  visits?: number
  resources?: Set<string>
  /** Constrain the first decision to the strategic pilot's offer. */
  incumbent?: boolean
  /** Take that run to access without any setup or detour. */
  immediate?: boolean
}
type Policy = Proof<Step>
type Solve = (scope: Scope, work: number, sufficient?: (p: Policy) => boolean) => {
  best?: Policy; pops: number
}
type Branch = Payoff & { path: string[]; goals: string[]; resources: string[] }

function summaries() {
  const cache = new Map<Policy, Branch>()
  return function summarize(proof: Policy): Branch {
    const { label, resource, access } = proof.move
    if (access) return { path: [label], goals: [access.server], resources: [], ...access }
    const known = cache.get(proof)
    if (known) return known
    const goals = new Set<string>(), resources = new Set<string>(resource && [resource] || [])
    let representative: Branch | undefined
    let floor = Infinity, win = 1, payoff = Infinity
    for (const child of proof.replies) {
      const branch = summarize(child)
      for (const g of branch.goals) goals.add(g)
      for (const f of branch.resources) resources.add(f)
      win = Math.min(win, branch.win)
      payoff = Math.min(payoff, branch.payoff)
      // Show the branch needing the most trips. On other replies
      // we can finish sooner, possibly at a different server.
      if (!representative || branch.visits > representative.visits ||
          branch.visits === representative.visits && child.value < floor) {
        representative = branch
        floor = child.value
      }
    }
    const row = { ...representative!, path: [label, ...representative!.path],
      goals: [...goals], resources: [...resources], win, payoff }
    cache.set(proof, row)
    return row
  }
}

export function matches(offer: Step['offer'], best: Pick) {
  if (offer?.action !== best.action) return false
  if (offer.action.runTargets && offer.breachServer !== best.breachServer) return false
  for (const k of ['card', 'server', 'power', 'sacrifice', 'target'] as const)
    if (offer.installChoice?.[k] !== best.installChoice?.[k]) return false
  return offer.boundaryChoices === best.boundaryChoices ||
    JSON.stringify(offer.boundaryChoices) === JSON.stringify(best.boundaryChoices)
}

export function chooseItinerary(x: Context, best: Pick, solve: Solve,
    ceiling: number, work: number): Pick {
  const summarize = summaries(), prior = x.m.runGoal
  const enough = (p: Policy) => p.value >= ceiling - 1 && summarize(p).visits === 1
  const budget = Math.min(work, 96)

  // Remember only what the previous plan needed. Search every
  // ordering afresh, including skipping steps after an easier rez.
  const left = prior ? prior.byVisit - completedVisits(x) : 0
  const warm = prior && left > 0 ?
    solve({ visits: left, resources: new Set(prior.resources) }, budget, enough).best : undefined
  let found = warm
  if (!found || !enough(found)) {
    const full = solve({}, found ? budget : work, enough).best
    if (full && full.value > (found?.value ?? -Infinity)) found = full
  }
  if (!found || found.value < 6) return best

  // A bounded search can find the goal via a detour before even
  // quoting the same setup with the detour omitted. Try removing
  // whole visits. All Corp replies must still be accounted for.
  while (summarize(found).visits > 1) {
    const { visits, resources } = summarize(found)
    const short = solve({ visits: visits - 1, resources: new Set(resources) }, budget, enough).best
    if (!short || short.value < found.value) break
    found = short
  }
  const offer = found.move.offer
  if (!offer) return best
  const { visits, server, path, goals, resources, win, payoff } = summarize(found)
  const itinerary = { server, value: found.value, visits, goals, resources, changed: best.action.key !== offer.action.key }

  const r = x.v.runner, alreadyWins = best.prize && best.prize + r.points >= r.goal
  if (alreadyWins && win === 1) {
    if (matches(offer, best)) return best
    const wins = (p: Policy) => summarize(p).win === 1
    const current = solve({ incumbent: true, visits, resources: new Set(resources) }, budget, wins).best
    if (current && wins(current)) return best
  }

  const same = goals.length === 1 && server ===
    (best.window?.server ?? best.breachServer ?? best.action.server ?? x.v.run?.server)
  const finishing = warm && prior && goals.every(g => prior.goals.includes(g))
  // Keep the strategic assessment of ordinary single accesses.
  // Setup can still repair an attack when it demonstrably improves
  // what we can achieve at access compared to going straight in.
  if (visits === 1 && win < 1 && !finishing) {
    if (!same || matches(offer, best)) return best
    const direct = solve({ incumbent: true, immediate: true }, budget)
    if (!direct.best || direct.pops >= budget || direct.best.value >= found.value ||
        summarize(direct.best).payoff >= payoff) return best
  }
  if (!(same || finishing) && found.value <= best.score + 0.25) return best
  return { ...offer, score: found.value,
    reason: 'Keep enough credits, cards and clicks for the next run.',
    sequence: path, itinerary }
}
