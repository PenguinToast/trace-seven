import { cardHints } from '../registry.ts'
import { baseDesign } from '../reboot.ts'
import type { Action, Face, Server, TraceBid, View } from '../types.ts'
import type { Context } from './context.ts'
import { contestAccess } from './psi.ts'
import { scoringBlocked, scoringPoints } from './corp/scoring.ts'
import { lethalTagDamage } from './corp/tactics.ts'
import { bypassBlocked, price } from './encounters.ts'
import { flatlineBlocked, meatBonus, meatShield, stolenLastTurn } from './historicalDamage.ts'
import { tagDamage } from './runner/targets.ts'
import { counters, isAgenda, left, plan, spec, visitRig } from './shared.ts'

// Forecast only from installed, active cards. At the actual bid the menu
// gives our exact limit and the trace supplies both modified strengths.
function funds(v: View, before = false) {
  const identity = v.runner.identity
  let link = identity.id === 'hoshiko_shiro_untold_protagonist' && identity.face ? 1 : spec(identity)?.link ?? 0
  let runner = v.run?.credits ?? 0
  visitRig(v, f => {
    if (f.suppressed || f.facedown) return
    const h = cardHints[f.id!]
    link += h?.linkBonus ?? 0
    if (before) runner += h?.beforeTraceIncome ?? 0
    if (h?.tracePool || (v.run && (f.id === 'ghost_runner' || f.id === 'mantle' || h?.runCredit === 'any')))
      runner += counters(f, 'credit')
  })
  const identityCard = v.corp.identity
  let corp = cardHints[identityCard.id!]?.tracePool && !identityCard.suppressed ? counters(identityCard, 'credit') : 0
  for (const s of v.servers) for (const f of s.root)
    if (f.rezzed && !f.suppressed && cardHints[f.id!]?.tracePool)
      corp += counters(f, 'credit')
  return { link, runner, corp }
}

export const estimatedLink = (v: View) => funds(v).link

// A tie evades an end-the-run trace. Reserve the entire post-rez
// bank and assume the earlier row fires. Don't reuse hosted credits
// here: the route already allocates its general run funding.
export function tracePassage(v: View, s: Server, ice: Face, rows: number, clicks: number, bank: number, budget: number) {
  const stop = cardHints[ice.id!]?.traceStop
  if (!stop || rows !== (stop.prior ? 2 : 1)) return
  const { link, corp } = funds(v)
  const income = stop.prior && 'income' in stop.prior ? stop.prior.income : 0
  const available = Math.max(0, corp + bank) + income
  let boost = available
  for (const f of s.root)
    if (f.rezzed && !f.suppressed) boost += cardHints[f.id!]?.rootTrace ?? 0
  for (const f of v.corp.scored) if (!f.suppressed) {
    if (f.id === 'net_quarantine') return
    boost += cardHints[f.id!]?.subTrace ?? 0
  }
  const cost = Math.max(0, boost + stop.base - link)
  const lost = Number(clicks > 0 && !!stop.prior && 'loseClick' in stop.prior)
  if (lost && cost && s.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.emptyPoolOnRunClick)) return
  // Share the reserved boost across layers. Earlier income can also
  // carry forward when link covered some or all of this trace.
  const traceReserve = Math.min(cost, available) - income
  if (cost <= budget) return { cost, traceReserve, traceBank: bank + income, clicks: lost, damage: 0, risk: lost * 1.2 }
}

// Regular credits to reserve when planning a trace operation. A tie evades.
export function traceBoostNeeded(v: View, base: number) {
  const f = funds(v.run ? { ...v, run: undefined } : v, true)
  return Math.max(0, f.link + v.runner.credits + f.runner + 1 - base - f.corp)
}

const stops = new Set(['resistor', 'holmegaard', 'security_nexus', 'draco', 'tmi'])
const tags = new Set([
  'sea_source', 'virgo', 'hunter', 'gutenberg', 'shadow', 'turnpike', 'news_hound', 'ip_block',
  'nbn_controlling_the_message', 'manhunt', 'citadel_sanctuary', 'restructured_datapool',
  'information_overload', 'muckraker', 'searchlight', 'matrix_analyzer', 'bernice_mai', 'siu',
])

// Rough maximum in pool credits. Preserve the money for a steal and
// distinguish a harmless tag from one that opens a damage finish.
function stakes(x: Context, t: TraceBid, runnerCash: number) {
  const { v } = x, { corp: c, runner: r } = v
  const id = baseDesign(t.id)
  const blast = cardHints[t.id]?.destroyRoomTrace
  if (blast) return blast > r.hand.length && !flatlineBlocked(v) ? Infinity : blast
  const row = x.face(t.uid)?.subs?.findLastIndex(s => s.fired)
  if (id === 'punitive_counterstrike') {
    const hit = stolenLastTurn(v) + meatBonus(v), shield = meatShield(v)
    if (shield === Infinity) return 0
    if (v.side === 'corp' || !hit || hit * (1 + c.clicks) > r.hand.length + shield) return Infinity
    return 2 * hit
  }
  if (id === 'hard_hitting_news' || cardHints[t.id]?.traceMarginTags !== undefined)
    return v.side === 'corp' || tagDamage(x, (r.tags ?? 0) + 4, true) > r.hand.length ? Infinity : 14
  if (tags.has(id)) {
    if (v.side === 'corp' && (id === 'sea_source' || cardHints[t.id]?.abilityTraceTag !== undefined)) return Infinity
    if (v.side === 'runner' && (v.active === 'corp' || !r.clicks) &&
        tagDamage(x, (r.tags ?? 0) + 1, true) > r.hand.length) return Infinity
    return id === 'bernice_mai' ? 5 : (r.tagPrice ?? 2) + 1
  }
  if (id === 'caduceus' && row === 0) return 2
  if ((id === 'viper' || id === 'uroboros') && row === 0) return r.clicks ? 1 : 0
  const server = x.server(v.run?.server)
  if (server && (cardHints[t.id]?.restrictAccessTrace !== undefined || stops.has(id) || id === 'caduceus' || id === 'viper' || id === 'uroboros')) {
    const value = contestAccess(x, server, runnerCash)
    const tag = id === 'draco' || id === 'security_nexus' ? 3 : 0
    return value === 'win' ? Infinity : Math.min(18, value + tag)
  }
  if (id === 'another_day_another_paycheck') return Math.max(0, c.points + r.points - 1)
  if (id === 'gemini') return r.hand.length < 1 + Number(t.base + (t.corp ?? 0) >= 5) ? Infinity : 2
  if (id === 'thoth' && row === 1) return Math.min(r.credits, r.tags ?? 0)
  if ((id === 'assassin' && row === 0) || id === 'shinobi' || id === 'flare' || id === 'thoth') {
    const hits = id === 'thoth' ? r.tags ?? 0 : id === 'flare' ? 2 : id === 'shinobi' ? (row ?? 0) + 1 : 3
    return r.hand.length < hits ? Infinity : 2 * hits + (id === 'flare' ? 4 : 0)
  }
  if (id === 'ichi_1_0' || id === 'ichi_2_0' || id === 'executive_functioning')
    return r.hand.length ? 6 : Infinity
  if (id === 'sagittarius' || id === 'taurus' || id === 'assassin') {
    const type = id === 'taurus' ? 'hardware' : 'program'
    let value = 0
    visitRig(v, f => { if (spec(f)?.type === type) value = Math.max(value, 3 + (spec(f).cost ?? 0)) })
    return value
  }
  return 4
}

export function traceBid(x: Context) {
  const { v } = x, t = v.traceBid
  if (!t || v.funding) return
  const bids = v.actions.filter((a): a is Action & { mode: number } =>
    a.kind === 'choice' && typeof a.mode === 'number' && a.mode >= 0)
  if (!bids.length) return
  const max = bids.reduce((n, a) => Math.max(n, a.mode), 0)
  const f = funds(v)
  let bid = 0
  if (v.side === 'runner') {
    const boost = t.corp ?? v.corp.credits + f.corp
    // Under Surveillance Sweep, Quarantine returns half the Runner's
    // payment to the Corp before its response.
    const refunds = t.runnerFirst ? v.corp.scored.filter(g => g.id === 'net_quarantine' && !g.suppressed).length : 0
    const evade = bids.find(a => t.link + a.mode >= t.base + boost + refunds * Math.floor(a.mode / 2))
    if (evade) {
      const pool = Math.max(0, evade.mode - f.runner)
      const cash = v.runner.credits - pool
      if (pool <= stakes(x, t, cash)) bid = evade.mode
      else if (x.opponent?.list && v.run && cardHints[t.id]?.traceStop &&
          x.face(t.uid)?.subs?.findLast(row => row.fired)?.subEffect?.end) {
        const prize = contestAccess(x, x.server(v.run.server)!, cash)
        if (prize === 'win' || pool <= prize) bid = evade.mode
      }
    } else if (cardHints[t.id]?.traceMarginTags !== undefined && !t.runnerFirst) {
      // Partial resistance still reduces the number of tags.
      bid = max
    }
  } else {
    const resistance = t.link + (t.runner ?? v.runner.credits + f.runner)
    const need = Math.max(0, resistance + 1 - t.base)
    const value = stakes(x, t, v.runner.credits)
    const cap = Math.min(max, f.corp + value)
    if (need <= cap) bid = need
    else if (t.runner === undefined && value > 0) bid = Math.min(max, f.corp)
    // A threshold effect can fire even when the trace fails.
    const repeat = (cardHints[t.id]?.traceRepeatAt ?? Infinity) - t.base
    if (value > 0 && max >= repeat && f.corp + 2 * value >= repeat)
      bid = Math.max(bid, repeat)
    if (cardHints[t.id]?.traceMarginTags !== undefined && need <= cap) {
      bid = marginBid(x, need, max, f.corp, t.base - resistance)
    }
  }
  const action = bids.find(a => a.mode === bid) ?? bids[0]
  return { action, ...plan(8, bid ? 'Spend enough to influence this trace.' : 'Keep your resources for the next window.') }
}

// Buy extra tags only after checking whether a smaller guaranteed
// margin would leave enough money for a damage finish this turn.
function marginBid(x: Context, need: number, max: number, recurring: number, margin: number) {
  const { v } = x
  const top = Math.max(need, Math.min(max, 5 - margin))
  for (let n = need; n <= top && v.corp.clicks; n++) {
    const after = { ...x, v: { ...v,
      runner: { ...v.runner, tags: (v.runner.tags ?? 0) + n + margin },
      corp: { ...v.corp, credits: v.corp.credits - Math.max(0, n - recurring) },
    } }
    if (v.corp.hand.some(f => lethalTagDamage(after, f, 'now'))) return n
  }
  const score = marginScore(x, v.corp.credits, v.corp.clicks, margin, recurring, max)
  if (score) return score.bid
  const hits = v.corp.hand.filter(f => cardHints[f.id!]?.tagDamage?.type && spec(f).type === 'operation')
  const reserve = hits.length ? Math.min(...hits.map(f => spec(f).cost ?? 0)) : 0
  return Math.max(need, Math.min(top, max - reserve))
}

export function traceScore(x: Context, price: number, base: number, clicks: number) {
  const { corp, runner } = x.v
  const cash = corp.credits - price
  const f = funds(x.v, true)
  return marginScore(x, cash, corp.clicks - clicks, base - f.link - runner.credits - f.runner, f.corp, cash + f.corp)
}

// Each point of trace margin buys one tag. Turning it into an
// advancement costs another credit. Bid for complete points only.
function marginScore(x: Context, cash: number, clicks: number,
  margin: number, recurring: number, max: number) {
  const { corp: c, runner: r } = x.v
  const installed = x.roots.find(isAgenda)
  if (clicks < (installed ? 1 : 2) || !c.hand.some(f => cardHints[f.id!]?.placeCounters?.amount === 'payUpToTags')) return
  let best: { bid: number; points: number } | undefined
  const goal = c.goal - c.points
  for (const f of installed ? [installed] : c.hand.filter(isAgenda)) {
    if (scoringBlocked(x, f, !installed) || left(f) <= 0) continue
    const base = scoringPoints(x, f)
    const batch = cardHints[f.id!]?.overadvancePoints ?? 0
    const extra = batch ? Math.max(0, goal - base) : 0
    for (let bonus = 0; bonus <= extra; bonus++) {
      const tokens = bonus ? Math.max(left(f), (spec(f).advancement ?? 0) + bonus * batch - counters(f)) : left(f)
      const bid = Math.max(0, Math.max(1, tokens - (r.tags ?? 0)) - margin)
      if (bid > max || cash - Math.max(0, bid - recurring) < tokens) break
      const points = Math.min(goal, base + bonus)
      if (!best || points > best.points || points === best.points && bid < best.bid)
        best = { bid, points }
    }
  }
  return best
}

// If the Corp cannot force the tag, it may still tax the bypass with
// recurring credits. On an actual trace the public bids replace this.
export function nexusCost(v: View, budget: number) {
  const f = funds(v, true)
  const floor = 5 + f.corp - f.link - f.runner
  return floor + v.corp.credits > budget ? Infinity : Math.max(0, floor)
}

export function nexus(x: Context) {
  const { v } = x, ice = x.face(v.run?.ice), s = x.server(v.run?.server)
  if (!ice || !s || bypassBlocked(ice, s)) return false
  const cost = nexusCost(v, v.runner.credits)
  return Number.isFinite(cost) && (cardHints[v.runSource?.id ?? '']?.runWithoutPrograms || price(x, ice, s) > cost)
}
