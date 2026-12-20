import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { iceClicks, iceEffects, remaining } from '../encounters.ts'
import { counters, isAgenda, remote } from '../shared.ts'
import { fundedSteals, paySteal, stealFee } from './targets.ts'

// Only trade clicks for the last layer. An inner stop could itself need
// clicks, and a click spent on a mixed layer can leave damage unbroken.
export function clickSteal(x: Context, site: Server, ice: Face, clicks: number, cash: number, price: number,
    hand = x.v.runner.hand.length) {
  if (!x.opponent?.list || !clicks || !(price > 0 && price <= cash) || !iceClicks(ice) ||
      !remote(site) || site.ice[0]?.uid !== ice.uid ||
      site.root.some(f => f.rezzed && !f.suppressed && cardHints[f.id!]?.emptyPoolOnRunClick)) return 0
  const effects = x.v.run?.ice === ice.uid ? remaining(ice)?.map(t => t.subEffect) : iceEffects(ice, site, x.v)
  if (!effects?.length || effects.some(fx => fx?.end !== 'run')) return 0
  const need = iceClicks(ice, effects.length)!
  if (need > clicks) return 0
  const prize = site.root.find(isAgenda)
  const budget = { credits: cash, clicks: clicks - need, hand, runCredits: 0, afterRun: 0 }
  const paid = { ...budget, credits: cash - price, clicks }
  if (prize) {
    const fee = stealFee(x, counters(prize), site)
    return paySteal(x, budget, prize.id!, fee, site) && !paySteal(x, paid, prize.id!, fee, site) ? need : 0
  }
  return fundedSteals(x, site, budget) - fundedSteals(x, site, paid) >= 0.2 ? need : 0
}
