import { generatedIds } from '../catalog.ts'
import { projectedAccesses } from '../engine/accessHints.ts'
import { cardHints } from '../registry.ts'
import type { Face, Server, View } from '../types.ts'
import { counters, remote } from './shared.ts'

// A replacement breach alone does not change where success triggers.
// In both cases the entry server still owns the ice and approach costs.
export function successSite(v: View, site: Server, via: string): Server {
  const alt = cardHints[via]?.alternateAccess
  return alt?.changesSuccess && alt.from === site.id ? v.servers.find(s => s.id === alt.breach)! : site
}

// A second R&D breach overlaps the first. A fresh event, growing
// virus or counters still available to spend can reach deeper.
export function historicalAccess(v: View, s: Server, via: string, repeat: boolean) {
  if (s.id !== 'rd' && s.id !== 'hq') return 0
  const n = projectedAccesses(v, s, cardHints, 1, {
    via, credits: v.runner.credits, usable(id) {
      if (!generatedIds.has(id)) return false
      const hint = cardHints[id]?.access
      return !repeat || s.id === 'hq' || hint?.when === 'source' || typeof hint?.cards === 'object'
    },
  })
  return Math.max(0, Math.min(n, s.id === 'rd' ? v.corp.deck : v.corp.hand.length) - 1)
}

// Income paid on a successful run's end can fund the next action.
// Keep it out of the budget for breaking ice and paying steal fees.
export function clickIncome(v: View, spent: number) {
  if (spent <= 0) return 0
  return spent * v.rig.reduce((n, f) =>
    n + (f.facedown || f.suppressed ? 0 : cardHints[f.id!]?.runClickIncome ?? 0), 0)
}

export function afterRunIncome(id: string, s: Server, accesses = 1) {
  const income = cardHints[id]?.runIncome
  return (income?.after ?? 0) + (income?.perIce ?? 0) * s.ice.length + (income?.perAccess ?? 0) * accesses
}

// Upper bound for a turn that includes a run event.
export function extraRunnerClicks(rig: View['rig']) {
  let total = 0
  for (const f of rig) {
    if (!f.id || f.facedown || f.suppressed) continue
    const hint = cardHints[f.id]
    total += (hint?.extraClicks?.clicks ?? 0) + (hint?.firstRunEventRefund ?? 0)
  }
  return total
}

export function publicRunCredits(v: View, s: Server) {
  let total = v.corp.badPub ?? 0
  for (const t of v.rig) if (fundsRun(t, s)) total += counters(t, 'credit')
  return total
}

export function fundsRun(t: Face, s: Server) {
  return !t.suppressed && !t.facedown && (cardHints[t.id!]?.runCredit === 'any' ||
    t.id === 'penumbral_toolkit' || t.id === 'trickster_taka' || t.id === 'mantle' ||
    t.id === 'cezve' && !remote(s))
}

// These credits pay for breaker abilities only. Hosted credits may
// have the additional restriction of a single piece of ice.
export function breakerFunds(v: View, ice?: Face) {
  const sources = ice ? ice.hosted ?? [] : v.rig
  const scope = ice ? 'hostBreaker' : 'breaker'
  let bank = 0
  for (const f of sources)
    if (!f.suppressed && !f.facedown && cardHints[f.id!]?.runCredit === scope) bank += counters(f, 'credit')
  return bank
}

// Bank reachable before the next contest. Each cash-out replaces one
// basic credit. Start-of-turn income and clickless abilities consume none.
export function contestBank(v: View, spare: number) {
  if (spare < 0) return -Infinity
  let bank = v.runner.credits + spare
  const cash: number[] = []
  for (const f of v.rig) {
    if (f.facedown || f.suppressed) continue
    const hint = cardHints[f.id!]
    const payout = hint?.counterPayout
    if (payout && v.active === 'corp' && counters(f, payout.counter)) bank += payout.credits
    if (hint?.powerIncome) bank += counters(f, 'power') * hint.powerIncome.gain
    if (hint?.startPayout && v.active === 'corp') bank += Math.min(counters(f, 'credit'), hint.startPayout)
    if (hint?.virus?.cashPerCounter) {
      const n = counters(f, 'virus') + (v.active === 'corp' ? hint.virus.growth ?? 0 : 0)
      if (n) cash.push(n * hint.virus.cashPerCounter - 1)
    }
  }
  return bank + cash.sort((a, b) => b - a).slice(0, spare).reduce((a, b) => a + b, 0)
}
