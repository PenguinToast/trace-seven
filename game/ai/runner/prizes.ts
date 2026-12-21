import { archivesDamage } from './grinder.ts'
import { stealGrip } from '../historicalDamage.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, isAgenda, plan, type Plan, remote, spec, stealValue, visitRig } from '../shared.ts'
import { accessWidth } from './closing.ts'
import { accessDamage, afterSteal, exposedAgenda, limitedSteals, localGripFee, matchingDepth, payOnAccess, paySteal, runnerPointTax, scoreDamage, stealDamage, stealFee, type StealBudget } from './targets.ts'

export function pointsInReach(x: Context, s: Server) {
  const tax = runnerPointTax(x)
  if (s.id === 'rd') return x.rd?.reduce((n, id) => n + (cards[id]?.type === 'agenda' ? stealValue(id) - tax : 0), 0) ?? 0
  if (s.id === 'hq') return x.opponent?.held?.reduce((n, id) =>
    cards[id].type === 'agenda' ? Math.max(n, stealValue(id) - tax) : n, 0) ?? 0
  const archives = s.id === 'archives'
  return (archives ? x.v.corp.discard : s.root).reduce((n, f) =>
    n + (isAgenda(f) ? stealValue(f.id!, archives) - tax : 0), 0)
}

// HQ accesses are unordered. Price a known steal as certain only when
// the breach reaches the whole hand. A partial sample can still be
// valuable, especially when a winning card was seen entering HQ.
function revealedHQ(x: Context, s: Server, via: string, budget: StealBudget) {
  const held = x.opponent?.held, size = x.v.corp.hand.length
  if (!held?.length || !size) return
  const count = Math.min(size, accessWidth(x, s, via, budget, true))
  let best: Plan | undefined
  for (const id of held) {
    if (cards[id].type !== 'agenda') continue
    const take = exposedAgenda(x, s, { uid: '', id }, budget)
    if (take && (!best || take.score > best.score)) best = take
  }
  if (!best) return held.length === size ? plan(-4, 'HQ holds no revealed agenda you can take now.') : undefined
  if (count === size) return { ...best, score: best.score + 12 }
  if (best.score > 0) return plan(Math.min(12, 3 + best.score) * count / size, 'Press HQ while it still holds a revealed agenda.')
}

// Extend an ordered line with basic runs only on open R&D. Every preceding
// card must leave the pile first. Run credits and access bonuses expire.
type Prizes = Plan & { remaining?: StealBudget }
export function centralPrizes(x: Context, s: Server, via: string, budget: StealBudget, first?: string): Prizes | undefined {
  const hint = cardHints[via]
  if (!x.opponent?.list || remote(s) || hint?.skipsCentralAccess || via === 'maintenance_access') return
  const pile = hint?.alternateAccess?.breach ?? s.id, archives = pile === 'archives'
  const site = pile === s.id ? s : x.server(pile)!
  if (pile === 'hq') return revealedHQ(x, site, via, budget)
  const r = x.v.runner, need = r.goal - r.points
  let ids: readonly string[]
  if (archives) {
    if (!x.v.corp.discard.some(isAgenda)) return
    // Choose a safe steal first and leave damage for the winning steal.
    const tax = runnerPointTax(x)
    const priority = (id: string) => stealValue(id, true) - tax >= need ? 30 :
      stealValue(id, true) - 4 * stealDamage(x, id) - (cardHints[id]?.stealCost?.credits ?? 0)
    ids = x.v.corp.discard.filter(isAgenda).sort((a, b) =>
      Number(b.uid === first) - Number(a.uid === first) || priority(b.id!) - priority(a.id!)).map(f => f.id!)
  } else {
    if (pile !== 'rd' || !x.rd?.length) return
    ids = x.rd
    // This replacement sees a group but can take only one member.
    if (hint?.matchCostLimit) {
      let best: Plan | undefined
      for (const id of ids.slice(0, matchingDepth(x.v, hint.matchCostLimit))) {
        if (cards[id]?.type !== 'agenda') continue
        const take = exposedAgenda(x, site, { uid: '', id }, budget)
        if (take && (!best || take.score > best.score)) best = take
      }
      return best && { ...best, score: 12 + best.score }
    }
  }
  return orderedPrizes(x, site, ids, archives ? ids.length : accessWidth(x, site, via, budget, true), budget)
}

function orderedPrizes(x: Context, site: Server, ids: readonly string[], count: number, budget: StealBudget): Prizes | undefined {
  const archives = site.id === 'archives', r = x.v.runner, need = r.goal - r.points
  const paid = { ...budget }, fee = stealFee(x, 0, site), tax = runnerPointTax(x)
  let points = 0, programs = -1, firstSteal = true, trash = 0, extraRuns = 0, bonus = 0
  for (const id of ids) {
    if (!id) break
    if (!count) {
      // Clearing blockers matters only if another run is needed. A
      // multiaccess can pass them without paying to trash anything.
      if (site.ice.length || site.root.length || !paid.clicks || extraRuns >= 3 ||
          trash > paid.credits + paid.runCredits) break
      paid.credits -= Math.max(0, trash - paid.runCredits)
      trash = 0
      extraRuns++
      paid.credits += paid.afterRun
      paid.runCredits = paid.afterRun = 0
      paid.clicks--
      count = 1
    }
    count--
    const access = archives ? 0 : accessDamage(x, id)
    paid.hand -= access
    if (paid.hand < 0) {
      if (extraRuns) break
      return plan(-50, 'Draw before the known damage on access.')
    }
    if (cards[id].type !== 'agenda') {
      trash += cards[id].trash ?? Infinity
      continue
    }
    const cost = cardHints[id]?.stealCost
    if (cost?.trashProgram && programs < 0) {
      programs = 0
      visitRig(x.v, f => { if (spec(f)?.type === 'program') programs++ })
    }
    if (!firstSteal && limitedSteals(x, site)) break
    const payment = paySteal(x, paid, id, fee, site)
    const gripCost = stealGrip(id, site) + localGripFee(site)
    if (!payment || paid.hand < gripCost || (cost?.trashProgram && !programs)) {
      trash = Infinity
      continue
    }
    if (cost?.trashProgram) programs--
    points += stealValue(id, archives) - tax
    if (points >= need)
      return { ...plan(48 - extraRuns, 'Take the known winning points before the Corp draws or shuffles.'), prize: points }
    // A nonwinning steal must survive retaliation before any later
    // card can be accessed. A scored-or-stolen trigger fires only once.
    if (firstSteal) {
      const single = exposedAgenda(x, site, { uid: '', id }, { ...paid, hand: paid.hand + access })
      if (!single) return plan(-50, 'Keep enough cards to survive the first steal.')
      bonus = Math.min(0, single.score - points)
    }
    const after = afterSteal(x, payment.clicks, payment.cash)
    paid.hand -= gripCost + stealDamage(x, id) + (firstSteal ? scoreDamage(x) : 0) + after.damage
    if (paid.hand < 0) return plan(-50, 'Survive the damage from all the agendas accessed together.')
    paid.clicks = after.clicks
    paid.credits = after.cash
    paid.runCredits = Math.max(0, paid.runCredits - fee - (cost?.credits ?? 0))
    firstSteal = false
  }
  if (archives) paid.hand -= archivesDamage(x)
  if (paid.hand < 0 && archives)
    return plan(-50, 'Draw before the known damage on access.')
  if (points) return {
    ...plan((archives ? 0 : 13) + points + bonus, 'Breach while you can still take the revealed agenda.'),
    prize: points, remaining: paid,
  }
  if (!count || archives)
    return plan(archives ? -17 : -4, 'This breach reaches no known points you can take now.')
}

// This access is already paid for. Only trash an incidental top card
// for points if the real offer leaves a winning sequence on open R&D.
export function opensWinningRun(x: Context, a: Action) {
  const read = x.v.accessing, r = x.v.runner
  if (!x.rd?.length || !r.clicks || a.accessSource || read?.from !== 'rd' || !read.total ||
      x.m.revealed?.access?.retained !== 1 || x.rd[0] !== read.id) return false
  const site = x.server('rd')!, width = read.total - read.index
  if (site.ice.length || site.root.length || width >= x.rd.length - 1) return false
  const price = a.creditCost ?? 0, temporary = x.v.run?.credits ?? 0
  const line = orderedPrizes(x, site, x.rd.slice(1), width, {
    hand: r.hand.length, clicks: r.clicks, afterRun: 0,
    credits: a.poolAfter ?? r.credits - Math.max(0, price - temporary),
    runCredits: Math.max(0, temporary - price),
  })
  return r.points + (line?.prize ?? 0) >= r.goal
}

// Once a tax has been trashed, a return can be cheaper than this
// breach. Keep the payment for a known installed agenda if the Runner
// has spare clicks or cards instead. The planner prices the trip itself.
export function strandsSteal(x: Context, s: Server, uid: string, cash: number) {
  const { runner: r, corp } = x.v
  if (!r.clicks || cash >= r.credits) return false
  const agenda = s.root.find(f => cards[(f.id ?? f.seenId)!]?.type === 'agenda')
  const id = agenda?.id ?? agenda?.seenId
  if (!id) return false
  const returnTo = { ...s, persistentUpgrades: undefined }
  const budget = { credits: r.credits, clicks: r.clicks - 1, hand: r.hand.length, runCredits: corp.badPub ?? 0, afterRun: 0 }
  const stripped = { ...returnTo, root: s.root.filter(f => f.uid !== uid) }
  return !!payOnAccess(x, budget, id, stealFee(x, counters(agenda), returnTo), returnTo) &&
    !payOnAccess(x, { ...budget, credits: cash }, id, stealFee(x, counters(agenda), stripped), stripped)
}

// Only positions ahead of the cursor can require another steal fee.
export function remainingFee(x: Context) {
  const read = x.v.accessing, cursor = x.m.revealed?.access
  const fee = stealFee(x)
  const site = x.server(read?.from)
  if (site && remote(site)) {
    const agenda = site.root.find(f => cards[(f.id ?? f.seenId)!]?.type === 'agenda')
    if (agenda) {
      const id = (agenda.id ?? agenda.seenId)!, r = x.v.runner
      // Don't reserve cash for this breach when a click, grip or
      // copy requirement already rules out its only agenda.
      const budget = { credits: Infinity, clicks: r.clicks, hand: r.hand.length, runCredits: 0, afterRun: 0 }
      if (!paySteal(x, budget, id, 0, site)) return 0
      return stealFee(x, counters(agenda), site) + (cardHints[id]?.stealCost?.credits ?? 0)
    }
  }
  if (!x.rd || !cursor || read?.from !== 'rd' || !read.total) return fee
  const ids = x.rd.slice(cursor.retained, cursor.retained + read.total - read.index)
  const tax = runnerPointTax(x)
  let reserve = 0, points = x.v.runner.points
  for (const id of ids) {
    if (cards[id]?.type !== 'agenda') continue
    reserve += fee + (cardHints[id]?.stealCost?.credits ?? 0)
    points += stealValue(id) - tax
    if (points >= x.v.runner.goal) break
  }
  return Math.max(fee, reserve)
}
