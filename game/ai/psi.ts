import { cardHints } from '../registry.ts'
import { baseDesign } from '../reboot.ts'
import type { Action, Face, Server } from '../types.ts'
import type { Context } from './context.ts'
import { estimates } from './native.ts'
import { knownCards } from './revealed.ts'
import { breakPool, spend } from './breakDiscounts.ts'
import { agendaRisk, centralAccesses } from './corp/agendaRisk.ts'
import { iceThreat } from './corp/defense.ts'
import { lethalTagDamage, tagDamage as operationDamage } from './corp/tactics.ts'
import { iceEffects, planBreak } from './encounters.ts'
import { canAvoidHit, forcedLethal } from './psiDanger.ts'
import { publicRunCredits, successSite } from './runEconomy.ts'
import { archiveHazard } from './runner/grinder.ts'
import { historicalIncome } from './runner/historical.ts'
import { accessDamage, clicksToClear, payOnAccess, paySteal, runnerPointTax, stealFee,
  tagDamage, trashCredits, trashPoints, trashPrice } from './runner/targets.ts'
import { counters, isAgenda, plan, remote, spec, stealValue, threat } from './shared.ts'

// Each row is one of our bids. Pick the distribution that does best
// against its worst opposing bid. With at most three bids per player,
// the optimum is a pure bid, a tie between two columns on an edge,
// or a three-way tie in the interior of the probability triangle.
export function psiMix(rows: number[][]) {
  const result = estimates?.psi(rows)
  if (result) return result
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

// If a reply defeats every bid, maximizing the minimum with credit
// prices can make us save a credit even when we're about to flatline.
// Compare survival (or immediate victory) on the replies we can answer.
function decisiveMix(x: Context, opposing: number[], outcomes: Outcome[][], loss: Outcome, win: Outcome) {
  for (const goal of [loss, win]) {
    const rows = outcomes.map(row => row.map(o => Number(goal === loss ? o !== loss : o === win)))
    const possible = opposing.filter((_, j) => rows.some(r => r[j]))
    if (!possible.length || rows.some(r => possible.every(b => r[b]))) continue
    const p = psiMix(rows.map(r => possible.map(b => r[b])))
    if (possible.length === opposing.length) return p
    // There is no guaranteed win/survival. Give recent voluntary bids
    // from this same game and legal range limited weight. Preserve at
    // least half the balanced policy even against a predictable player.
    const samples = knownCards(x.v, x.m)?.psi?.filter(s =>
      s.id === x.v.psiBid!.id && s.limit === opposing.length - 1 && possible.includes(s.bid))
    if (!samples?.length) return p
    const hits = rows.map((r, i) => p[i] * samples.reduce((n, s) => n + r[s.bid], 0))
    const total = hits.reduce((sum, n) => sum + n, 0)
    const weight = Math.min(0.5, samples.length / (4 + samples.length))
    return total ? p.map((n, i) => (1 - weight) * n + weight * hits[i] / total) : p
  }
}

// Value the access still possible *after* paying the bid. Never assume a
// hidden root is a particular agenda, even when its title is in the list.
export function contestAccess(x: Context, server: Server | undefined, credits: number): number | 'win' {
  if (!server) return 0
  // Before success the Runner may still abandon a dangerous breach.
  const result = accessOutcome(x, server, credits)
  return result === 'flatline' ? 0 : result
}

function accessOutcome(x: Context, server: Server, credits: number, onlySource = false): Outcome {
  const { v } = x, { corp: c, runner: r } = v
  if (v.run?.noAccess || v.run?.replacement) return 0
  const source = v.psiBid?.uid ?? v.traceBid?.uid
  const event = cardHints[v.runSource?.id ?? ''], via = event?.alternateAccess
  const site = !onlySource && via?.from === server.id ? x.server(via.breach)! : server
  const roots = site.root.filter(t => onlySource ? t.uid === source : t.uid !== source)
  const archives = site.id === 'archives'
  const seen = !onlySource && archives ? roots.concat(c.discard) : [...roots]
  const accesses = onlySource || remote(site) || archives ? 0 : centralAccesses(v, site)
  const single = !accesses ? undefined :
    site.id === 'hq' && c.hand.length === 1 ? c.hand[0].id ?? x.opponent?.held?.[0] :
    site.id === 'rd' && accesses === 1 && c.deck && !event?.bottomAccess ? x.rd?.[0] : undefined
  if (single) seen.push({ id: single, uid: '' })
  const budget = { hand: r.hand.length, credits, clicks: r.clicks, runCredits: 0, afterRun: 0 }
  const tax = runnerPointTax(x)
  let value = 0
  for (const t of seen) {
    const id = t.id ?? t.seenId
    if (!id) continue
    const f = t.id ? t : { ...t, id }, installed = roots.includes(t)
    const damage = archives && !installed ? archiveHazard(id) : accessDamage(x, id, installed ? f : undefined, site.id)
    if (damage > budget.hand) {
      // Only call a mandatory hit decisive when there is no other
      // access to win first, payment to withhold or known prevention.
      if (seen.length === 1 && (!accesses || single) && cardHints[id]?.accessDamage?.cost === 0 &&
          !canAvoidHit(x)) return 'flatline'
      continue
    }
    if (isAgenda(f)) {
      if (v.run?.noSteal || !paySteal(x, { ...budget, hand: budget.hand - damage }, id, stealFee(x, counters(f), site), site))
        continue
      const points = stealValue(id, archives) - tax
      const contest = !installed && cardHints[id]?.psiToStealUninstalled && c.credits
      if (!contest && r.points + points >= r.goal) return 'win'
      value += c.points + (spec(f).points ?? 0) >= c.goal ? 20 : 4 * points
    } else if ((installed || !archives) && spec(f).trash != null &&
        trashPrice(x, f, installed ? site : undefined) <= credits + trashCredits(v, f)) {
      if (r.points + trashPoints(x, f) >= r.goal) return 'win'
      value += 2
    }
  }
  if (onlySource || single || v.run?.noSteal || credits < stealFee(x, 0, site)) return value
  if (remote(site) && roots.some(t => !t.id && !t.seenId)) {
    const likely = x.agendaProbability(site)
    value += 1 + likely * (threat(v) >= 4 ? 18 : 8)
  }
  if ((site.id === 'hq' && c.hand.length) || (site.id === 'rd' && c.deck)) {
    const taxed = tax ? { ...v, runner: { ...r, points: r.points - accesses * tax } } : v
    const fee = stealFee(x, 0, site)
    const risk = agendaRisk(taxed, site, accesses, undefined, id =>
      !(c.credits && cardHints[id]?.psiToStealUninstalled) && !!payOnAccess(x, budget, id, fee, site),
      event?.bottomAccess ? undefined : x.rd)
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
    if (target && forcedLethal(x, site, f, credits))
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

// Mind Game changes the destination. A successful bid does not remove
// the risk of a steal. Among equally harmless breaches prefer one that
// won't just trigger another redirect.
function redirectRisk(x: Context, site: Server, credits: number) {
  const prize = contestAccess(x, site, credits)
  if (prize === 'win') return Infinity
  const repeats = site.ice.some(f => f.id === 'mind_game' && !f.suppressed)
  return prize + Number(repeats) * 0.1
}

// Follow through on the same valuation when the Corp wins the right to
// choose an encounter or trash a redirect. A free return buys nothing.
export function psiFollowUp(x: Context, a: Action, f?: Face) {
  const { v } = x
  if (!v.focus || v.psiBid || !v.run) return
  const effect = cardHints[v.focus.id!]?.psi
  if (v.focus.id !== 'mind_game' && effect !== 'forceEncounter' && effect !== 'repeatIce') return
  // A paid ability can remove the last card in the attacked remote
  // before the current decision window closes.
  const attacked = x.server(v.run.server)
  if (!attacked) return
  const credits = v.runner.credits + (v.run.credits ?? 0) +
    publicRunCredits(v, attacked) - (v.corp.badPub ?? 0)
  if (v.focus.id === 'mind_game' && a.kind === 'choice') {
    const site = v.servers.find(s => s.label === a.label)
    if (site) return plan(10 / (1 + redirectRisk(x, site, credits)), 'Keep agendas out of vulnerable servers and Archives.')
  }
  if (effect === 'forceEncounter' && a.kind === 'select' && f?.rezzed && spec(f).type === 'ice') {
    const site = v.servers.find(s => s.ice.includes(f))
    if (!site) return
    const cost = obstacle(x, site, credits, f)
    return cost.lethal ? plan(30, 'Exploit a window to deal damage before the Runner can recover.')
      : plan(Math.min(15, cost.tax), 'Keep agendas out of vulnerable servers and Archives.')
  }
  if (effect === 'repeatIce' && a.answer !== undefined) {
    const use = obstacle(x, attacked, credits).tax > 0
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

type Outcome = number | 'win' | 'flatline'
type Stakes = { match: Outcome; differ: Outcome }

// Several older contests have no run at all. Value the actual prize
// (or damage) before considering the cost of the two sealed bids.
function printedStakes(x: Context, id: string, credits: number): Stakes {
  const { runner: r } = x.v, grip = r.hand.length
  const loss = (n: number): Stakes => ({ match: 0, differ: -n })
  const hit = (n: number): Outcome => n > grip ? 'flatline' : -2 * n
  if (cardHints[id]?.psiToStealUninstalled) {
    const budget = { hand: grip, credits, clicks: r.clicks, runCredits: 0, afterRun: 0 }
    const site = x.server(x.v.accessing?.from ?? x.v.run?.server)
    if (x.v.run?.noSteal || !paySteal(x, budget, id, stealFee(x), site)) return loss(0)
    const points = stealValue(id, site?.id === 'archives') - runnerPointTax(x)
    return { match: r.points + points >= r.goal ? 'win' : 4 * points, differ: 0 }
  }
  switch (baseDesign(id)) {
    case 'aiki': return { match: hit(2), differ: grip + Math.min(2, r.deck) < 2 ? 'flatline' : 0 }
    case 'mganga': return { match: hit(1), differ: hit(2) }
    case 'mamba': return { match: 0, differ: hit(1) }
    case 'chetana':
    case 'psychic_field': return loss(2 * grip)
    case 'upayoga': return loss(Math.min(2, credits))
    case 'voter_intimidation': return loss(x.v.rig.some(f => spec(f)?.type === 'resource') ? 5 : 0)
    case 'dedicated_neural_net': return loss(x.v.corp.hand.length > 1 ? 4 : 0)
    case 'mind_game': {
      const site = x.server(x.v.run?.server)
      if (!site) return loss(0)
      const other = x.v.servers.filter(s => s !== site)
      const risk = Math.min(...other.map(s => redirectRisk(x, s, credits)))
      return { match: contestAccess(x, site, credits), differ: Number.isFinite(risk) ? risk : 'win' }
    }
    case 'marcus_batty':
    case 'bullfrog':
    case 'clairvoyant_monitor': {
      const server = x.server(x.v.run?.server)
      return { match: contestAccess(x, server, credits), differ: baseDesign(id) === 'marcus_batty' ? -3 : 0 }
    }
    default: return loss(3)
  }
}

export function psiBid(x: Context, roll?: number) {
  const { v } = x, { psiBid: bid, corp: c, runner: r } = v
  if (!bid || !x.skirmish) return
  const source = bid.copiedFrom ?? bid.id
  const effect = cardHints[source]?.psi
  let choices = v.actions.filter((a): a is Action & { mode: number } => a.pickPurpose === 'psiBid' && typeof a.mode === 'number')
  if (!choices.length) return
  const funds = bid.available ?? { corp: c.credits, runner: r.credits + (v.run?.credits ?? 0) }
  const corp = v.side === 'corp'
  const limit = bid.limit ?? 2
  const opposing = [0, 1, 2].filter(n => n <= limit && n <= (corp ? funds.runner : funds.corp))
  const site = x.server(v.run?.server)
  const core = effect === 'coreInsteadOfNet' ? coreSwing(x) : undefined
  // A success payout can cover a steal after passing the last ice.
  // It cannot finance the bid itself or an intervening encounter.
  const via = v.runSource?.id ?? ''
  const beforeSuccess = v.run && ['movement', 'encounter', 'approach-server', 'approach-ice'].includes(v.run.phase)
  const income = beforeSuccess && site && !bid.poolLocked && !v.run?.noSpend
    ? historicalIncome(x, successSite(v, site, via)) + (cardHints[via]?.runIncome?.success ?? 0) : 0
  // Each entry is the Runner's payoff at that remaining budget. Keep
  // a certain win distinct from even a very valuable speculative access.
  const stakes = [0, 1, 2].map<Stakes>(n => {
    const credits = Math.max(0, funds.runner - n)
    if (!effect) return printedStakes(x, source, credits)
    if (effect === 'bonusAccessRD') return { match: c.deck >= 2 ? 3 : 0, differ: 0 }
    if (effect === 'coreOrTag') return { match: 0, differ: -3 }
    if (core !== undefined) return { match: 0, differ: -core }
    if (!site) return { match: 0, differ: 0 }
    if (effect === 'accessOnlySource')
      return { match: accessOutcome(x, site, credits), differ: accessOutcome(x, site, credits, true) }
    const prize = contestAccess(x, site, credits + income)
    if (effect === 'endRun') return { match: prize, differ: 0 }
    const { tax, paid, lethal } = effect === 'repeatIce' ? obstacle(x, site, credits)
      : forcedEncounter(x, bid.uid, credits)
    if (lethal) return { match: prize, differ: 'flatline' }
    // The Runner can abandon a redirect. Do not charge for both a
    // failed breach and the breaks the Runner could never afford.
    const after = paid > credits ? 0 : contestAccess(x, site, credits - paid + income)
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
  // Income after the reveal softens the liquidity cost. It cannot
  // increase either player's legal bid.
  const refund = c.identity.suppressed ? 0 : cardHints[c.identity.id!]?.psiIncome ?? 0
  if (corp && effect === 'coreInsteadOfNet' && r.tags && c.clicks && r.hand.length) {
    const finish = choices.filter(a => {
      const after = { ...x, v: { ...v, corp: { ...c, credits: c.credits - a.mode + refund },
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
      price(r.credits, funds.runner, rb) - price(c.credits + refund, funds.corp + refund, cb)
    return corp ? net : -net
  }))
  const terminal = decisiveMix(x, opposing, choices.map(a => opposing.map(other => result(a.mode, other))), loss, win)
  const p = terminal ?? psiMix(payoffs)
  let pick = p.indexOf(Math.max(...p))
  if (roll !== undefined) {
    let cumulative = 0
    const order = p.map((_, i) => i)
    if (terminal) order.sort((i, j) => p[j] - p[i])
    for (const i of order) if (roll < (cumulative += p[i])) { pick = i; break }
  }
  return { ...plan(4, 'Keep your secret bid hard to predict.'), action: choices[pick] }
}
