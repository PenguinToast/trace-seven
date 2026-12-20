import type { Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { counters, isAgenda, remote, stealValue, type Plan } from '../shared.ts'
import { fastWindow, scoreWindow } from './scoreWindow.ts'
import { accessDamage, paySteal, stealFee, type StealBudget } from './targets.ts'

// All alternatives start with the same potential loss to a Corp score.
// Credit a continuation only for the part it prevents. This also prices
// setup before a breach, using the resources left at access.
function urgency(points: number, wins: number) {
  return 2.5 * points + 20 * wins
}

// With one unidentified root, an ambush and a decisive agenda are
// mutually exclusive. How often can we pay to win now on the very
// card that lets the Corp win next turn if we wait?
export function decisiveContest(x: Context, site: Server, budget: StealBudget) {
  if (!x.opponent?.list || site.root.length !== 1 || site.root[0].id) return 0
  const { runner, corp } = x.v
  const card = site.root[0], fee = stealFee(x, counters(card), site)
  let chance = 0
  for (const t of scoreWindow(x, site).candidates) {
    if (corp.points + t.points < corp.goal || runner.points + stealValue(t.id) < runner.goal) continue
    const hand = budget.hand - accessDamage(x, t.id, card, site.id)
    if (hand >= 0 && paySteal(x, { ...budget, hand }, t.id, fee, site)) chance += t.ready
  }
  return chance
}

export function contest(x: Context, site: Server, budget: StealBudget, cards = 1) {
  const forecast = remote(site) ? scoreWindow(x, site) : fastWindow(x)
  const placed = !remote(site) ? 0 : Math.max(0, ...site.root.map(f => !f.id || isAgenda(f) ? counters(f) : 0))
  const fee = stealFee(x, placed, site)
  let points = 0, wins = 0, ready = 0
  for (const t of forecast.candidates) {
    if (!paySteal(x, budget, t.id, fee, site)) continue
    ready += t.ready
    points += t.points * t.ready
    if (x.v.corp.points + t.points >= x.v.corp.goal) wins += t.ready
  }
  // Approximate the first payable hit on random HQ accesses. Taking a
  // second agenda would not deny a second full set of scoring clicks.
  if (ready && cards !== 1) {
    const reach = cards < 1 ? cards : (1 - (1 - Math.min(1, ready)) ** cards) / ready
    points *= reach
    wins *= reach
  }
  return {
    value: urgency(points, wins),
    window: points ? { server: site.id, points, wins } : undefined,
  }
}

// An HQ transfer can buy time without removing the installed agenda.
// Compare the *same* roots before and after payment. Only credit the
// largest change, since the Corp shares its clicks and bank across sites.
export function delayScore(x: Context, bank: number, after: number): Pick<Plan, 'score' | 'window'> {
  let score = 0, window: Plan['window']
  if (x.hard && x.opponent?.list && after < bank) {
    for (const s of x.v.servers) {
      if (!remote(s)) continue
      const before = scoreWindow(x, s, bank), later = scoreWindow(x, s, after)
      const points = before.points - later.points, wins = before.wins - later.wins
      // Delay is temporary. A steal denies the points permanently.
      const value = 0.5 * urgency(points, wins)
      if (value > score) {
        score = value
        window = { server: s.id, points, wins }
      }
    }
  }
  return { score, window }
}
