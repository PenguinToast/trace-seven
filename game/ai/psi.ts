import { cards } from '../catalog.ts'
import { cardHints } from '../registry.ts'
import type { Action, Face, Server } from '../types.ts'
import type { Context } from './context.ts'
import { breakPool, spend } from './breakDiscounts.ts'
import { agendaRisk, centralAccesses } from './corp/agendaRisk.ts'
import { iceThreat } from './corp/defense.ts'
import { lethalTagDamage, tagDamage as operationDamage } from './corp/tactics.ts'
import { iceEffects, planBreak } from './encounters.ts'
import { clicksToClear, paySteal, stealFee, tagDamage } from './runner/targets.ts'
import { counters, isAgenda, plan, remote, spec, stealValue, threat } from './shared.ts'

// Each row is one of our bids. Pick the distribution that does best
// against its worst opposing bid. With at most three bids per player,
// the optimum is a pure bid, a tie between two columns on an edge,
// or a three-way tie in the interior of the probability triangle.
export function psiMix(rows: number[][]) {
  const n = rows.length, m = rows[0].length
  let best: number[] = [], value = -Infinity
  function consider(weights: number[]) {
    const total = weights.reduce((sum, w) => sum + w, 0)
    if (!total) return
    const p = weights.map(w => w / total)
    if (p.some(w => w < 0)) return
    const floor = Math.min(...rows[0].map((_, j) => rows.reduce((sum, row, i) => sum + p[i] * row[j], 0)))
    if (floor > value + 1e-9) {
      value = floor
      best = p
    }
  }
  for (let i = 0; i < n; i++) consider(rows.map((_, k) => Number(i === k)))
  for (let a = 0; a < m; a++) for (let b = 0; b < a; b++) {
    const d = rows.map(row => row[a] - row[b])
    for (let i = 0; i < n; i++) for (let j = 0; j < i; j++)
      if (d[i] * d[j] < 0) consider(rows.map((_, k) => k === i ? d[j] : k === j ? -d[i] : 0))
  }
  if (n === 3 && m === 3) {
    // The cross product is perpendicular to both column differences.
    const a = rows.map(r => r[1] - r[0]), b = rows.map(r => r[2] - r[0])
    consider([a[1]*b[2] - a[2]*b[1], a[2]*b[0] - a[0]*b[2], a[0]*b[1] - a[1]*b[0]])
  }
  return best
}

// Value the access still possible *after* paying the bid. Never assume a
// hidden root is a particular agenda, even when its title is in the list.
function access(x: Context, server: Server, credits: number): number | 'win' {
  const { v } = x, { corp: c, runner: r } = v
  const source = v.psiBid?.uid
  const site = cardHints[v.runSource?.id ?? '']?.alternateAccess?.breach === 'rd' ? x.server('rd')! : server
  const roots = site.root.filter(t => t.uid !== source)
  const seen = site.id === 'archives' ? roots.concat(c.discard) : roots
  const budget = { hand: r.hand.length, credits, clicks: r.clicks, runCredits: 0, afterRun: 0 }
  const affordable = (id: string, advances = 0) => !!paySteal(x, budget, id, stealFee(x, advances))
  let value = 0
  for (const f of seen) {
    if (isAgenda(f)) {
      if (!affordable(f.id!, counters(f))) continue
      const points = stealValue(f.id!, site.id === 'archives')
      if (r.points + points >= r.goal) return 'win'
      value += c.points + (spec(f).points ?? 0) >= c.goal ? 20 : 4 * points
    } else if (roots.includes(f) && f.id && (spec(f).trash ?? Infinity) <= credits) value += 2
  }
  if (credits < stealFee(x)) return value
  if (remote(site) && roots.some(t => !t.id)) {
    const likely = x.agendaProbability(site)
    value += 1 + likely * (threat(v) >= 4 ? 18 : 8)
  }
  if ((site.id === 'hq' && c.hand.length) || (site.id === 'rd' && c.deck)) {
    const accesses = centralAccesses(v, site)
    const risk = agendaRisk(v, site, accesses, undefined, affordable, x.rd)
    if (risk?.win === 1) return 'win'
    value += risk ? 9 * risk.hit + 25 * risk.win : (threat(v) >= 4 ? 6 : 3) * Math.min(3, accesses)
  }
  return value
}

// A redirect reuses the entire row. A forced encounter can only use
// one other rezzed ice. Share limited breaks within the repeated row.
function obstacle(x: Context, server: Server, credits: number, target?: Face) {
  const site = target ? { ...server, ice: [target] } : server
  const pool = breakPool(x)
  let tax = 0, paid = 0
  for (const f of [...site.ice].reverse()) {
    if (!f.rezzed || f.suppressed || cardHints[f.id!]?.psi === 'forceEncounter') continue
    const quote = planBreak(x, f, site, '', pool, { credits: credits - paid })
    const effects = iceEffects(f, site)
    // A redirect permits a jack out. A forced encounter can deal
    // damage first, even on a run with no valuable access.
    if (target && !Number.isFinite(quote.cost) && (effects[0]?.damage ?? 0) > x.v.runner.hand.length)
      return { tax: Infinity, paid: 0, lethal: true }
    if (effects.some(e => e?.end === 'run' || e?.noSteal)) {
      paid += quote.cost
      if (paid > credits) return { tax: Infinity, paid, lethal: false }
    }
    spend(pool, quote.used, quote.grip)
    tax += iceThreat(x, f, site, quote.cost)
  }
  return { tax, paid, lethal: false }
}

function forcedEncounter(x: Context, source: string, credits: number) {
  let best = { tax: 0, paid: 0, lethal: false }
  for (const s of x.v.servers) for (const ice of s.ice) {
    if (ice.uid === source || !ice.rezzed) continue
    const cost = obstacle(x, s, credits, ice)
    if (cost.lethal) return cost
    if (cost.tax > best.tax) best = cost
  }
  return best
}

// Follow through on the same valuation when the Corp wins the right to
// choose an encounter or trash a redirect. A free return buys nothing.
export function psiFollowUp(x: Context, a: Action, f?: Face) {
  const { v } = x
  if (!v.focus || v.psiBid || !v.run) return
  const effect = cardHints[v.focus.id!]?.psi
  const credits = v.runner.credits + (v.run.credits ?? 0)
  if (effect === 'forceEncounter' && a.kind === 'select' && f?.rezzed && spec(f).type === 'ice') {
    const site = v.servers.find(s => s.ice.includes(f))
    if (!site) return
    const cost = obstacle(x, site, credits, f)
    return cost.lethal ? plan(30, 'Exploit a window to deal damage before the Runner can recover.')
      : plan(Math.min(15, cost.tax), 'Keep agendas out of vulnerable servers and Archives.')
  }
  if (effect === 'repeatIce' && a.answer !== undefined) {
    const s = x.server(v.run.server)
    const use = s && obstacle(x, s, credits).tax > 0
    return plan(a.answer === use ? 8 : 0, 'Keep agendas out of vulnerable servers and Archives.')
  }
}

// A pool credit is more valuable near zero. Temporary credits can pay a
// bid or a steal, but have little value once the run ends.
function price(pool: number, available: number, bid: number) {
  const cash = Math.max(0, bid - Math.max(0, available - pool))
  return 0.2 * (bid - cash) + 0.6 * cash + Math.max(0, Math.min(3, pool) - (pool - cash))
}

// The same card leaves the grip either way. The extra value is the
// smaller hand limit, especially if it costs the Runner their last spare
// card against a damage operation. A live first-core reward can reverse it.
function coreSwing(x: Context) {
  const { runner: r, corp: c, side } = x.v
  if (!r.hand.length) return 0
  const tags = r.tags ?? 0
  const hit = side === 'runner' ? tagDamage(x, tags) : Math.max(0, ...c.hand.map(f =>
    (spec(f).cost ?? 0) <= c.credits + 2 ? operationDamage(f.id!, tags) : 0))
  const loss = r.handSize <= 2 ? 8 : r.handSize <= 3 || hit >= r.handSize - 1 ? 3 : 1
  const reward = cardHints[r.identity.id!]?.firstCore
  if (!reward || r.identity.suppressed || r.identity.turnLimits?.[0]?.used) return loss
  return loss - Math.min(r.deck, reward.draw) - Math.min(c.deck + c.hand.length, reward.sabotage)
}

export function psiBid(x: Context, roll?: number) {
  const { v } = x, { psiBid: bid, corp: c, runner: r } = v
  if (!bid || !x.skirmish) return
  const effect = cardHints[bid.copiedFrom ?? bid.id]?.psi
  if (!effect) return
  let choices = v.actions.filter((a): a is Action & { mode: number } => a.pickPurpose === 'psiBid' && typeof a.mode === 'number')
  if (!choices.length) return
  const funds = bid.available ?? { corp: c.credits, runner: r.credits + (v.run?.credits ?? 0) }
  const corp = v.side === 'corp'
  const opposing = [0, 1, 2].filter(n => n <= (corp ? funds.runner : funds.corp))
  const site = x.server(v.run?.server)
  const core = effect === 'coreInsteadOfNet' ? coreSwing(x) : undefined
  // Each entry is the Runner's payoff at that remaining budget. Keep
  // a certain win distinct from even a very valuable speculative access.
  type Outcome = number | 'win' | 'flatline'
  const stakes = [0, 1, 2].map<{ match: Outcome; differ: Outcome }>(n => {
    const credits = Math.max(0, funds.runner - n)
    if (core !== undefined) return { match: 0, differ: -core }
    if (!site) return { match: 0, differ: 0 }
    const prize = access(x, site, credits)
    if (effect === 'endRun') return { match: prize, differ: 0 }
    if (effect === 'accessOnlySource') {
      const trash = cards[bid.id].trash
      return { match: prize, differ: trash != null && credits >= trash ? 2 : 0 }
    }
    const { tax, paid, lethal } = effect === 'repeatIce' ? obstacle(x, site, credits)
      : forcedEncounter(x, bid.uid, credits)
    if (lethal) return { match: prize, differ: 'flatline' }
    // The Runner can abandon a redirect. Do not charge for both a
    // failed breach and the breaks the Runner could never afford.
    const after = paid > credits ? 0 : access(x, site, credits - paid)
    return { match: prize, differ: after === 'win' ? after : Math.max(0, after - tax) }
  })
  // Never gamble away a forced block to save a credit, or price the
  // Runner out of the very steal they are bidding to reach.
  function result(own: number, other: number) {
    const s = stakes[corp ? other : own]
    return own === other ? s.match : s.differ
  }
  const win = corp ? 'flatline' : 'win', loss = corp ? 'win' : 'flatline'
  const forced = choices.filter(a => opposing.every(other => result(a.mode, other) === win))
  if (forced.length) choices = forced
  const safe = choices.filter(a => opposing.every(other => result(a.mode, other) !== loss))
  if (safe.length) choices = safe
  const live = choices.filter(a => opposing.some(other => result(a.mode, other) === win))
  if (live.length) choices = live
  if (corp && effect === 'coreInsteadOfNet' && r.tags && c.clicks && r.hand.length) {
    const finish = choices.filter(a => {
      const after = { ...x, v: { ...v, corp: { ...c, credits: c.credits - a.mode },
        runner: { ...r, hand: r.hand.slice(1) } } }
      return c.hand.some(f => lethalTagDamage(after, f, 'now'))
    })
    if (finish.length) choices = finish
  }
  const tags = r.tags ?? 0
  const clear = !corp && v.run && tags && clicksToClear(tags, r.credits) <= r.clicks && tagDamage(x, tags) > r.hand.length
  const payoffs = choices.map(a => opposing.map(other => {
    const cb = corp ? a.mode : other, rb = corp ? other : a.mode
    const outcome = result(a.mode, other)
    const exposed = clear && clicksToClear(tags, Math.min(r.credits, funds.runner - rb)) > r.clicks
    const net = (outcome === 'win' ? -50 : outcome === 'flatline' ? 50 : (exposed ? 20 : 0) - outcome) +
      price(r.credits, funds.runner, rb) - price(c.credits, funds.corp, cb)
    return corp ? net : -net
  }))
  const p = psiMix(payoffs)
  let pick = p.indexOf(Math.max(...p))
  if (roll !== undefined) {
    let cumulative = 0
    for (let i = 0; i < p.length; i++) if (roll < (cumulative += p[i])) { pick = i; break }
  }
  return { ...plan(4, 'Keep your secret bid hard to predict.'), action: choices[pick] }
}
