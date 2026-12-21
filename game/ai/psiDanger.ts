import { cardHints } from '../registry.ts'
import type { Face, Server } from '../types.ts'
import type { Context } from './context.ts'
import { breakPool } from './breakDiscounts.ts'
import { lethalSubs, markedBypassCost, openIce, planBreak } from './encounters.ts'
import { flatlineBlocked } from './historicalDamage.ts'
import { breakerFunds } from './runEconomy.ts'
import { iceBlank, visitRig } from './shared.ts'

export function canAvoidHit(x: Context, breach = true) {
  const { v } = x
  // An unresolved draw, replacement or prevention makes the hit
  // uncertain. Don't declare either a win or a flatline from it.
  let possible = flatlineBlocked(v)
  const check = (f: Face) => {
    const h = cardHints[f.id!]
    if (!f.suppressed && !f.facedown && (h?.beforeDamage || breach && (h?.accessListener || h?.boundaryListener)))
      possible = true
  }
  check(v.runner.identity)
  if (v.runSource) check(v.runSource)
  visitRig(v, check)
  return possible
}

// A forced encounter has no jack-out before subroutines. Count damage
// before a possible exit, even when a harmless row fires first. The
// Runner needn't buy a full break just to survive it.
export function forcedLethal(x: Context, site: Server, f: Face, credits: number) {
  const { v } = x
  if (!lethalSubs(f, site, v) || canAvoidHit(x, false)) return false
  const bank = credits + breakerFunds(v) + breakerFunds(v, f)
  const partial = planBreak(x, f, site, v.runSource?.id, breakPool(x), { credits: bank, rows: 1 })
  if (partial.cost <= bank) return false
  const pass = openIce(x, f, site, v.runner.clicks, bank)
  return !pass || pass.damage > v.runner.hand.length
}

// Before the bid menu opens, use only public, active effects and the
// unrestricted run purse. Breaker-only funds can answer the encounter
// but cannot match a bid. Test the most money left after a mismatch.
export function forcedPsiLoss(x: Context, site: Server, ice: Face, credits: number, corp: number,
    grip: number, clicks: number, via: string) {
  if (!ice.rezzed || iceBlank(ice) || cardHints[ice.id!]?.psi !== 'forceEncounter' ||
      credits >= Math.min(corp, 2) || credits < 0 || cardHints[via]?.beforeDamage ||
      markedBypassCost(x, ice, site) <= credits) return false
  const { v } = x
  if (credits >= 1 && [...v.runner.other, ...v.corp.other].some(f =>
    !f.suppressed && f.otherZone === 'resolving' && cardHints[f.id!]?.noSecretTwo)) return false
  if (grip > v.runner.hand.length) return false
  const runner = { ...v.runner, clicks, hand: v.runner.hand.slice(0, grip) }
  const board = { ...x, v: { ...v, runner } }
  return v.servers.some(s => s.ice.some(t => t.uid !== ice.uid && t.rezzed && !iceBlank(t) &&
    forcedLethal(board, { ...s, ice: [t] }, t, credits)))
}
