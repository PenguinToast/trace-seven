import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { completedVisits } from '../intent.ts'
import { replyValue, type Proof } from '../replySearch.ts'
import type { Pick } from '../shared.ts'

type Payoff = { server: string; visits: number; win: number; payoff: number }
export type Step = {
  afterVisit?: number
  situation?: string
  label: string
  resource?: string
  offer?: { action: Action } & Partial<Pick>
  access?: Payoff
}
export type Scope = {
  visits?: number
  explore?: boolean
  guide?: Set<string>
  first?: Action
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
    let floor = Infinity
    const branches: Branch[] = []
    for (const child of proof.replies) {
      const branch = summarize(child)
      for (const g of branch.goals) goals.add(g)
      for (const f of branch.resources) resources.add(f)
      branches.push(branch)
      // Show the branch needing the most trips. On other replies
      // we can finish sooner, possibly at a different server.
      if (!representative || branch.visits > representative.visits ||
          branch.visits === representative.visits && child.value < floor) {
        representative = branch
        floor = child.value
      }
    }
    const row = { ...representative!, path: [label, ...representative!.path],
      goals: [...goals], resources: [...resources],
      win: replyValue(branches, b => b.win, proof.probabilities),
      payoff: replyValue(branches, b => b.payoff, proof.probabilities) }
    cache.set(proof, row)
    return row
  }
}

// Moves that worked in a cheaper search get priority in each new
// observation. They must still be legal and payable there.
function guidance(plan: Policy) {
  const labels = new Set<string>(), seen = new Set<Policy>()
  function read(p: Policy) {
    if (seen.has(p)) return
    seen.add(p)
    labels.add(p.move.label)
    labels.add(p.move.situation + '/' + p.move.label)
    p.replies.forEach(read)
  }
  read(plan)
  return labels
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
    beatsStaying: (leaving: Policy, stay: Action, visits: number, pricedJack: boolean) => boolean,
    ceiling: number, work: number, options?: Pick[]): Pick {
  const summarize = summaries(), prior = x.m.runGoal
  const enough = (p: Policy) => p.value >= ceiling - 1 && summarize(p).visits === 1
  const budget = Math.min(work, 96)

  // Retry promising moves early. No ordering or target is binding.
  const left = prior ? prior.byVisit - completedVisits(x) : 0
  const warm = prior && left > 0 ?
    solve({ visits: left, resources: new Set(prior.resources), guide: prior.guide && new Set(prior.guide) },
      x.v.run ? budget : Math.max(work, 192), enough).best : undefined
  let found = warm
  if (!found || !enough(found)) {
    const full = solve({}, found ? budget : work, enough).best
    if (full && full.value > (found?.value ?? -Infinity)) found = full
  }
  const pricedJack = found?.move.offer?.action.kind === 'jack-out' && found.value >= 6
  if (!found || !enough(found)) {
    const first = found?.move.offer?.action.kind === 'jack-out'
      ? x.v.actions.find(a => a.kind === 'continue') : undefined
    const guide = found && guidance(found)
    const jack = first && found
    const beatsJack = (p: Policy) => !!jack && p.value >= jack.value
    const through = solve({ explore: true, guide, first }, first ? 768 : work, first ? beatsJack : enough).best
    if (through && through.value >= (found?.value ?? -Infinity)) found = through
  }
  if (!found || found.value < 6) return best

  // Before overturning the ordinary recommendation, try its actual
  // first move with the same information, payments and lookahead.
  if (!matches(found.move.offer, best) && summarize(found).win < 1) {
    const tie = found.value - 0.01
    const keep = solve({ incumbent: true, explore: true, guide: guidance(found) },
      Math.max(96, work), p => p.value >= tie).best
    if (keep && keep.value >= tie) found = keep
  }

  // A bounded search can find the goal via a detour before even
  // quoting the same setup with the detour omitted. Try removing
  // whole visits. All Corp replies must still be accounted for.
  let shorter: Policy | undefined
  while (summarize(found).visits > 1) {
    const { visits, resources } = summarize(found)
    const short = solve({ visits: visits - 1, resources: new Set(resources) }, budget, enough).best
    shorter = short
    if (!short || short.value < found.value) break
    found = short
  }
  const offer = found.move.offer
  if (!offer) return best
  const { visits, server, path, goals, resources, win, payoff } = summarize(found)
  const itinerary = { server, value: found.value, visits, goals, resources, changed: best.action.key !== offer.action.key }

  const r = x.v.runner, alreadyWins = best.prize && best.prize + r.points >= r.goal
  const trash = best.action.access === 'trash'
  if (trash && win !== 1) return best
  if ((alreadyWins || trash) && win === 1) {
    if (matches(offer, best)) return best
    const wins = (p: Policy) => summarize(p).win === 1
    const current = solve({ incumbent: true, visits, resources: trash ? undefined : new Set(resources) }, budget, wins).best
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
  // Developing the rig or bank can already be preferable to this
  // opening run. Count how much the extra visit adds over making
  // that same opening once. A marginal chance of a second look
  // needn't justify giving up a better setup turn.
  if (shorter && win < 1 && !finishing && !best.window && !best.breachServer && !best.action.server &&
      (offer.breachServer || offer.action.server) && shorter.move.offer?.action === offer.action) {
    const ordinary = options?.find(t => t.action === offer.action)
    if (ordinary && found.value - shorter.value < best.score - ordinary.score) return best
  }
  if (!(same || finishing) && found.value <= best.score + 0.25) {
    // A strategic score for opening a server needn't mean we can
    // pay when we get there. If we could win this turn, price both
    // opening moves through access on the same scale before deciding.
    if (!win || !(x.v.run || best.breachServer || best.action.server || best.window)) return best
    const value = found.value
    const rival = solve({ incumbent: true, explore: true }, work, p => p.value >= value)
    // A high pilot score can be conditional on a defense staying
    // down. Keep a proven win across all modeled replies even if
    // no complete policy starts with that optimistic recommendation.
    if (rival.best ? rival.best.value >= found.value || summarize(rival.best).win >= win : win < 1)
      return best
  }
  if (offer.action.kind === 'jack-out' && best.action.kind === 'continue' && win < 1 &&
      !beatsStaying(found, best.action, visits, pricedJack)) return best
  return { ...offer, score: found.value,
    reason: 'Keep enough credits, cards and clicks for the next run.',
    sequence: path, itinerary: { ...itinerary, guide: Array.from(guidance(found)).slice(0, 48) } }
}
