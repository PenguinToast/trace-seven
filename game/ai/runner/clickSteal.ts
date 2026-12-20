import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceClicks, iceEffects, remaining } from '../encounters.ts'
import { counters, isAgenda, remote } from '../shared.ts'
import { clickIncome, contestBank } from '../runEconomy.ts'
import { accessWidth } from './closing.ts'
import { centralPrizes } from './prizes.ts'
import { canRecover, fundedSteals, payOnAccess, stealFee, type StealBudget } from './targets.ts'

// Compare the resources at access, after any inner ice. Reserve the
// clicks to break every stop on this layer before promising a steal.
export function clickSteal(x: Context, site: Server, ice: Face, via: string, clicks: number, cash: number, price: number,
    hand: number, remainingRoute?: (b: StealBudget) => StealBudget | undefined) {
  if (!x.opponent?.list || !clicks || !(price > 0 && price <= cash) || !iceClicks(ice, 1, x.v) ||
      cardHints[via]?.skipsCentralAccess || cardHints[via]?.alternateAccess ||
      site.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.emptyPoolOnRunClick)) return 0
  const effects = x.v.run?.ice === ice.uid ? remaining(ice)?.map(t => t.subEffect) : iceEffects(ice, site, x.v)
  if (!effects?.length || effects.some(fx => fx?.end !== 'run')) return 0
  const need = iceClicks(ice, effects.length)!
  if (need > clicks) return 0
  const prize = site.root.find(isAgenda)
  if (!prize && remote(site) && !site.root.some(f => !f.id && !x.m.checked?.includes(f.uid))) return 0
  const quote = remainingRoute ?? ((b: StealBudget) => b)
  const budget = quote({ credits: cash, clicks: clicks - need, hand, runCredits: 0, afterRun: 0 })
  if (!budget) return 0
  const paid = quote({ credits: cash - price, clicks, hand, runCredits: 0, afterRun: 0 })
  if (!remote(site)) {
    // A known payable prize takes priority. With a blind access,
    // compare the chance of retaining each still-possible steal fee.
    const left = centralPrizes(x, site, via, budget)
    const right = paid && centralPrizes(x, site, via, paid)
    const advantage = (left?.prize ?? 0) - (right?.prize ?? 0)
    if (advantage) return advantage > 0 ? need : 0
    if ((left?.score ?? 0) > 0 && (right?.score ?? 0) <= 0) return need
    if ((right?.score ?? 0) > 0 && (left?.score ?? 0) <= 0) return 0
    if ((left && left.score < -20) || !canRecover(x, budget.hand, budget.credits, budget.clicks)) return 0
    if (!paid) return need
    const size = site.id === 'rd' ? x.v.corp.deck : x.v.corp.hand.length
    const width = Math.min(size, accessWidth(x, site, via, budget, true))
    const blind = site.id === 'rd' ? width > (x.rd?.slice(0, width).filter(Boolean).length ?? 0) :
      site.id === 'hq' ? size > (x.opponent.held?.length ?? 0) : x.v.corp.discard.some(f => !f.id)
    const gain = blind ? fundedSteals(x, site, budget) - fundedSteals(x, site, paid) : 0
    if (gain <= 0) return 0
    // Save only ordinary credits. Run money left unspent expires.
    // Compare against the clicks that could rebuild either bank.
    const extra = paid.clicks - budget.clicks
    const bank = x.v.runner.credits
    const saved = Math.min(bank, budget.credits) - Math.min(bank, paid.credits) + clickIncome(x.v, extra)
    const value = Math.max(1.5 * extra, contestBank(x.v, extra) - contestBank(x.v, 0))
    return saved >= value ? need : 0
  }
  if (prize) {
    const fee = stealFee(x, counters(prize), site)
    return payOnAccess(x, budget, prize.id!, fee, site) && !(paid && payOnAccess(x, paid, prize.id!, fee, site)) ? need : 0
  }
  if (!paid) return x.agendaProbability(site) >= 0.2 ? need : 0
  return fundedSteals(x, site, budget) - fundedSteals(x, site, paid) >= 0.2 ? need : 0
}
