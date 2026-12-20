import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { bank, counters, isAgenda, plan, skip, spec } from '../shared.ts'
import { remoteDenial } from './denial.ts'
import { accessDamage, ambushBuffer, canRecover, encounterBudget, installedTrashDamage, runShield, valuable } from './targets.ts'

type Budget = { credits: number; runCredits: number; hand: number; clicks: number }

// Only the selected card is accessed. Neither the attacked pile nor
// adjacent upgrades in the destination root get a breach.
function removal(x: Context, site: Server, f: Face, b: Budget) {
  const { v } = x
  const printed = spec(f)?.trash
  if (printed == null || isAgenda(f)) return
  const damage = Math.max(accessDamage(x, f.id!, f), ambushBuffer(x, { ...site, root: [f] }, b))
  const left = b.hand - damage
  if (left < 0) return
  const cup = v.rig.some(t => t.id === 'cupellation' && !t.facedown && !t.suppressed && !t.hosted?.length)
  const free = v.rig.some(t => t.id === 'gourmand' && !t.facedown && !t.suppressed)
  // Hosting avoids the trash trigger. Net protection won't stop meat damage.
  const hit = installedTrashDamage(x)
  const host = cup && (printed > 1 || hit > 0) && b.credits + b.runCredits + bank(v, 'fencer_fueno') >= 1
  const grip = Math.max(0, left - runShield(x)) - (host ? 0 : hit)
  const cost = host ? 1 : free ? 0 : Math.max(0, printed - bank(v, 'azimat'))
  const fee = Math.max(0, cost - b.runCredits - bank(v, 'fencer_fueno'))
  if (grip < 0 || fee > b.credits || !canRecover(x, grip, b.credits - fee, b.clicks)) return
  let value = valuable(f.id!, true) * 0.75 + remoteDenial(x, site, f)
  // Remove damage on every scoring turn or an extra fee on every steal.
  if (cardHints[f.id!]?.firstAgendaDamage || f.id === 'magistrate_revontulet') value += 5
  if (f.id === 'cohort_guidance_program' && x.opponent?.possible('regenesis')) value += 2
  if (f.counters?.credit && f.counters.credit <= 3) value -= 2
  return { score: value - 0.35 * fee - damage - (host ? 0 : hit), fee }
}

function otherRoot(x: Context, site: Server, f: Face, b: Budget) {
  if (f.id) return removal(x, site, f, b)
  // Against remote-based scoring, the last root matters even when its
  // title is unknown. Price only possible non-agendas; a staged agenda
  // pays nothing. Don't guess an identity from a previous HQ access.
  if (counters(f) || !remoteDenial(x, site, f) || b.hand < ambushBuffer(x, site, b)) return
  const scout = x.opponent!
  let total = 0, reward = 0, fee = 0
  for (const id in scout.list) {
    if (cards[id].type !== 'asset' && cards[id].type !== 'upgrade') continue
    const n = scout.possible(id)
    if (!n) continue
    total += n
    const quote = removal(x, site, { ...f, id }, b)
    if (!quote) continue
    reward += n * Math.max(0, quote.score)
    fee = Math.max(fee, quote.fee)
  }
  if (reward) return { score: reward / total * (1 - x.agendaProbability(site)), fee }
}

// Re-evaluate the offered cards after success. The Corp can rez, move
// or sacrifice the intended target while we pass the ice.
export function pinholePick(x: Context, f: Face) {
  const { v } = x, r = v.runner
  const site = v.servers.find(s => s.root.includes(f))
  if (!site) return skip
  const b = { credits: r.credits, runCredits: encounterBudget(v) - r.credits,
    hand: r.hand.length + runShield(x), clicks: r.clicks }
  const quote = otherRoot(x, site, f, b)
  if (quote) return plan(quote.score, 'Remove a valuable card from another server.')
  if (b.hand < ambushBuffer(x, { ...site, root: [f] }, b)) return skip
  return plan(f.id ? -1 : 0, 'Check another root for a later run.')
}

export function pinholeTarget(x: Context, entry: Server, budget: Budget) {
  let best: { score: number; fee: number } | undefined
  for (const site of x.v.servers) {
    if (site.id === entry.id || !site.ice.length) continue
    for (const f of site.root) {
      const quote = otherRoot(x, site, f, budget)
      if (quote && quote.score > (best?.score ?? 0)) best = quote
    }
  }
  return best
}
