import { cardHints } from '../registry.ts'
import { baseDesign } from '../reboot.ts'
import type { Action, Face, Server, TraceBid, View } from '../types.ts'
import type { Context } from './context.ts'
import { contestAccess } from './psi.ts'
import { scoringBlocked, scoringPoints } from './corp/scoring.ts'
import { lethalTagDamage } from './corp/tactics.ts'
import { bypassBlocked, price } from './encounters.ts'
import { flatlineBlocked, meatBonus, meatShield, stolenLastTurn } from './historicalDamage.ts'
import { trashQuote } from './runner/accessResult.ts'
import { closeRun, payBoundary, restrictedTrash, type Boundary } from './runner/boundary.ts'
import { breachGoal, winningValue, type BreachValue } from './runner/breachGoals.ts'
import { launch, projectRun } from './runner/passage.ts'
import { routeOdds } from './runner/runs.ts'
import { tagDamage } from './runner/targets.ts'
import { counters, isAgenda, left, plan, remote, spec, visitRig } from './shared.ts'
import { traceFunds as funds, tracePrice } from './traceFunds.ts'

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
    if (cardHints[f.id!]?.ignoreFirstTraceLink) return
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
  if (v.run && (cardHints[t.id]?.restrictAccessTrace !== undefined || stops.has(id) || id === 'caduceus' || id === 'viper' || id === 'uroboros')) {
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

// Losing still allows access to the upgrade. Only the other cards
// justify a bid, and their costs come out of the balance after the tie.
function payForAccess(x: Context, t: TraceBid, bid: number, traceOnly: number) {
  const { v } = x, run = v.run
  if (!run || !x.opponent?.list || cardHints[t.id]?.restrictAccessTrace === undefined) return
  const site = x.server(run.server)
  if (!site) return false
  const source = site.root.find(f => f.uid === t.uid)
  if (!bid || !source) return
  if (run.noAccess || run.noSteal) return false
  const goal = breachGoal(x, site, v.runSource?.id, source.uid)
  if (!goal) return

  const arrival = launch(x, site)!
  const here: Boundary = { ...arrival, kind: 'access', site: site.id }
  const fee = remote(site) && !v.corp.identity.suppressed ? cardHints[v.corp.identity.id!]?.remoteAccessCost ?? 0 : 0
  const spent = tracePrice(bid, run.credits ?? 0, traceOnly)
  const before = payBoundary(here, fee)
  const after = payBoundary(here, spent + fee)
  if (!before || !after) return false
  const access = goal.evaluate(after.x, after.budget)
  if (access.win >= 1) return true
  if (access.unresolved) return
  const worth = (quote: BreachValue) => quote.value - winningValue * quote.fatal
  const gain = worth(access)
  const pool = before.budget.credits - after.budget.credits
  if (gain <= 0 || gain < pool) return false
  const remove = trashQuote(before.x, source, before.budget)
  if (!remove) return true

  // A tie can leave only the cheaper of two possible agendas within
  // reach. Compare both routes on the same scale, including denial
  // when it is the Corp that could win by scoring here.
  if (remote(site) && before.budget.clicks > 0 && worth(goal.evaluate(before.x, before.budget)) > gain) {
    const removed = restrictedTrash(before, source)
    const next = removed && closeRun(removed)
    const target = next?.server(site.id)
    if (next && target) {
      const retry = breachGoal(next, target)
      if (retry) {
        const trip = routeOdds(next, target, '', 6, { atAccess: (b, site) => {
          const a = site === target ? next : projectRun(next, { ...next.v,
            servers: next.v.servers.map(t => t === target ? site : t) })
          return worth(retry.evaluate(a, b))
        } })
        if ((trip?.accessValue ?? 0) > gain + 1e-6) return false
      }
    }
  }
  return !!trashQuote(after.x, source, after.budget) || gain >= pool + remove.value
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
    // When the Runner bids first, each active source pays the Corp
    // independently before its response.
    const steps = t.runnerFirst ? v.corp.scored.flatMap(f => {
      const step = cardHints[f.id!]?.runnerTraceCreditStep
      return step && !f.suppressed ? [step] : []
    }) : []
    const evade = bids.find(a => {
      let strength = t.base + boost
      for (const step of steps) strength += Math.floor(a.mode / step)
      return t.link + a.mode >= strength
    })
    if (evade) {
      const pool = Math.max(0, evade.mode - f.runner)
      const cash = v.runner.credits - pool
      if (payForAccess(x, t, evade.mode, f.traceOnly) ?? pool <= stakes(x, t, cash)) bid = evade.mode
      else if (x.opponent?.list && v.run && cardHints[t.id]?.traceStop &&
          x.face(t.uid)?.subs?.findLast(row => row.fired)?.subEffect?.end) {
        const prize = contestAccess(x, x.server(v.run.server), cash)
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
