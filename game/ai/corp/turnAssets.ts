import { advanceable, assetTriggers, cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import { turnPayout } from '../traits.ts'
import type { Context } from '../context.ts'
import { payout } from '../resources.ts'
import { counters, isAgenda, left, plan, type Plan, skip, spec, threat } from '../shared.ts'

const starts = new Set(assetTriggers.turnStart)
const ends = new Set(assetTriggers.turnEnd)
const beforeTurn = ({ v }: Context) => v.active === 'corp' && v.phase === 'start-window'

// Guaranteed net income on a legal one-click offer. Extra draws or a
// terminal change which plays remain, so leave those to the sequence search.
export function cashGain(x: Context, a: Action, f = x.face(a.card)): number {
  if (a.kind === 'credit') return 1
  if (!f || a.secondary || a.earlyAnswer || (a.clickCost ?? 1) !== 1) return 0
  const hint = cardHints[f.id!]
  const mine = hint?.economyAction
  if (a.kind === 'ability' && mine?.clicks === 1)
    return mine.fromCounters ? Math.min(mine.credits, counters(f, 'credit')) : mine.credits
  if (a.kind !== 'play' || a.server || spec(f).type !== 'operation' ||
      spec(f).subtypes.includes('terminal') || hint?.refill?.draw || hint?.refill?.loseClick) return 0
  const paid = a.creditCost ?? spec(f).cost ?? 0
  const gross = payout(x, f)
  return Math.max(0, gross - paid)
}

// Funding shared by the single-agenda and multi-agenda forecasts.
// Count a transaction once and remove it from the hand being sampled.
export function bankAction(x: Context, a: Action, f?: Face): Context | undefined {
  const c = x.v.corp
  const spend = a.kind === 'play' ? f ?? x.face(a.card) : undefined
  const cash = cashGain(x, a, f)
  if (!cash) return
  const corp = { ...c, credits: c.credits + cash, clicks: c.clicks - 1,
    hand: spend ? c.hand.filter(t => t !== spend) : c.hand, discard: spend ? [...c.discard, spend] : c.discard }
  return { ...x, v: { ...x.v, corp } }
}

export function startIncome(x: Context, roots = x.roots) {
  const start = { ...x, v: { ...x.v, phase: 'start-window' as const } }
  const income = (t: Face) => t.rezzed && !t.suppressed ? immediateIncome(start, t) : 0
  return roots.reduce((n, t) => n + income(t) +
    (t.hosted?.reduce((k, h) => k + (h.hostedState === 'installed' ? income(h) : 0), 0) ?? 0), 0)
}

// Only an imminent payout to the pool offsets the scoring server's
// defense budget. Credits loaded onto an asset aren't spendable yet.
export function immediateIncome(x: Context, f: Face) {
  if (!beforeTurn(x)) return 0
  const rule = cardHints[f.id!]?.startIncome
  if (rule) {
    if (rule.largerHQ && x.v.corp.hand.length <= x.v.runner.hand.length) return 0
    return rule.stored ? Math.min(rule.credits, counters(f, 'credit')) : rule.credits
  }
  const payout = cardHints[f.id!]?.startPayout
  if (payout) return f.rezzed ? Math.min(payout, counters(f, 'credit')) : payout
  const prediction = cardHints[f.id!]?.predictRDType
  if (prediction && x.rd?.[0]) return prediction
  switch (f.id) {
    case 'ubiquitous_vig': return counters(f)
    case 'idiosyncresis': return 3 * counters(f)
    default: return turnPayout[f.id!] ?? 0
  }
}

const canAdvance = (f: Face) => isAgenda(f) ? left(f) > 0 : advanceable.has(f.id!)
export const fireClearinghouse = (x: Context, f?: Face) =>
  counters(f) > x.v.runner.hand.length || counters(f) >= 4

// Svyatogor's optional payment can otherwise dismantle a scoring server.
export const expendable = (x: Context, f: Face) =>
  x.roots.includes(f) && spec(f).type === 'asset' && !f.rezzed && !counters(f) &&
  (x.roots.some(t => t !== f && t.id === f.id) || x.v.corp.credits < 3)

function usefulAtStart(x: Context, f: Face): boolean {
  const { corp: c, runner: r, servers } = x.v
  const payout = cardHints[f.id!]?.startIncome
  if (payout?.largerHQ && c.hand.length <= r.hand.length) return false
  if (payout && c.deck <= 1 && (payout.drawWhenEmpty && !counters(f, 'credit') ||
      c.hand.length - r.hand.length >= (payout.drawAtSurplus ?? Infinity))) return false
  switch (f.id) {
    case 'clearinghouse': return fireClearinghouse(x, f)
    case 'charlotte_cacador': return counters(f) > 0 && c.deck > 2
    case 'idiosyncresis':
    case 'ubiquitous_vig': return counters(f) > 0
    case 'luana_campos': return !!c.badPub && c.deck > 2
    case 'nihilo_agent': return !!c.badPub && !r.tags
    case 'anthill_excavation_contract': {
      const draws = x.roots.filter(t => t.rezzed && (t.id === f.id ||
        (t.id === 'nico_campaign' && counters(t, 'credit') <= 3))).length
      return c.deck >= draws + 2 // This contract and the mandatory draw.
    }
    case 'csr_campaign': return c.deck > 2
    case 'gaslight': return c.deck > 1
    case 'warm_reception': return c.hand.some(t => !isAgenda(t) && spec(t).type !== 'operation')
    case 'cohort_guidance_program':
      return (c.deck > 1 && c.hand.some(t => !isAgenda(t))) ||
        (c.discard.some(t => t.facedown) && x.roots.some(canAdvance))
    case 'hearts_and_minds': {
      const board = [...x.roots, ...servers.flatMap(s => s.ice)]
      const bare = servers.some(s => !s.ice.length && s.root.includes(f))
      return board.some(t => canAdvance(t) &&
        (bare || board.some(p => p !== t && counters(p) && !isAgenda(p))))
    }
    case 'svyatogor_excavator': return x.roots.some(t => t !== f && expendable(x, t))
    case 'plutus':
      return c.hand.filter(t => !isAgenda(t)).length >= 3 &&
        c.discard.some(t => spec(t)?.subtypes.includes('transaction') && (spec(t).cost ?? 0) <= c.credits)
    default: return true
  }
}

// Undefined delegates cards with no turn trigger to the on-demand policy.
// All difficulty levels keep the same information and timing discipline.
export function rezTurnAsset(x: Context, f: Face): Plan | undefined {
  const id = f.id!
  if (!starts.has(id) && !ends.has(id)) return
  const { v } = x
  if (id === 'dr_vientiane_keeling' && v.active === 'runner' && v.window === 'response' &&
      !v.runner.clicks && v.runner.hand.length >= v.runner.handSize)
    return plan(9, 'Lower the Runner’s hand limit before they discard.')
  if (id === 'daily_quest')
    return v.active === 'corp' && !v.corp.clicks && (v.phase === 'action' || v.window === 'response')
      ? plan(7, 'Daily Quest can only be rezzed during the action phase. This is your last opportunity.') : skip
  if (ends.has(id) && v.active === 'corp' && v.window === 'end-window')
    return plan(8, 'Rez just before the discard phase ends to receive the effect this turn.')
  if (v.window === 'approach-server' && x.server(v.run?.server)?.root.includes(f)) {
    if (id === 'charlotte_cacador' && counters(f)) return plan(9, 'Cash in the counter before access.')
    if (id === 'public_access_plaza' && threat(v) >= 2)
      return plan(8, 'Give the Runner a tag if they trash this asset.')
  }
  if (!starts.has(id) || !beforeTurn(x) || !usefulAtStart(x, f)) return skip
  return plan(7 + immediateIncome(x, f), 'Rez just before your turn begins to receive the first effect.')
}

export function turnAssetAbility(x: Context, f: Face): Plan | undefined {
  if (f.id === 'charlotte_cacador' && x.v.window === 'approach-server' &&
      x.server(x.v.run?.server)?.root.includes(f))
    return plan(9, 'Take three credits before the Runner can trash Charlotte.')
  if (f.id === 'janaina_jk_dumont_kindelan' && counters(f, 'credit') >= 3)
    return plan(9, 'Take the hosted credits and install another card from HQ.')
}
