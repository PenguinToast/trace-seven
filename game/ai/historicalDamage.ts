import { cards } from '../catalog.ts'
import { baseDesign } from '../reboot.ts'
import { cardHints } from '../registry.ts'
import type { Action, Server, View } from '../types.ts'
import type { Context } from './context.ts'
import { counters, plan, visitRig } from './shared.ts'

// Share the tag threshold and multiplier with the Runner's estimates.
// The current offer, when available, is authoritative for legality.
export function operationHit(id: string, tags: number) {
  const rule = cardHints[id]?.tagDamage
  if (!rule || rule.onScore || tags < (rule.minimum ?? 1)) return 0
  return rule.perTag ? Math.min(tags * (rule.multiplier ?? 1), rule.max) : rule.max
}

export const historicalMeat = new Set(Object.keys(cardHints).filter(id => {
  const hit = cardHints[id]?.tagDamage
  return hit?.type === 'meat' && !hit.spendsTag && !hit.onScore
}))

export function flatlineBlocked(v: View) {
  const id = v.corp.identity
  return !!(id.face && !id.suppressed && cardHints[id.id!]?.coreThenProtect)
}

export function meatBonus(v: View) {
  return v.corp.scored.reduce((n, f) => n + (f.suppressed ? 0 : cardHints[f.id!]?.scoredMeatBonus ?? 0), 0)
}

// A finite pool across a sequence of hits. Avoid assuming that the
// Runner holds particular cards or will pay to prevent damage.
export function meatShield(v: View) {
  let shield = 0
  visitRig(v, f => {
    if (f.suppressed || f.facedown) return
    const rule = cardHints[f.id!]?.meatShield
    if (!rule || rule.once && f.turnLimits?.[0]?.used) return
    shield += rule.amount === 'all' ? Infinity : rule.amount === 'power' ? counters(f, 'power') : rule.amount
  })
  return shield
}

export function stealGrip(id: string, site?: Server) {
  const extra = site?.root.some(f => baseDesign(f.id!) === 'ben_musashi' && f.rezzed && !f.suppressed) ? 2 : 0
  return extra + (cardHints[id]?.stealDamageCost ?? 0) + (cardHints[id]?.stealCost?.grip ?? 0)
}
export function emptyAgendaHost(v: View) {
  let open = false
  visitRig(v, f => {
    if (cardHints[f.id!]?.hostInsteadOfSteal && !f.suppressed && !f.facedown && !f.hosted?.length) open = true
  })
  return open
}
// Mandatory access damage is not a cost of stealing.
export function costlySteal(id: string) {
  const h = cardHints[id]
  return !!(h?.stealCost || h?.stealDamage || h?.stealDamageCost || h?.psiToStealUninstalled || h?.stolenPoints)
}
export function canPayHistoricalSteal(v: View, id: string, grip: number) {
  if (grip < stealGrip(id)) return false
  if (id === 'obokata_protocol') {
    let blocked = v.runSource?.id === 'the_noble_path'
    visitRig(v, f => { if (f.id === 'guru_davinder' && !f.suppressed && !f.facedown) blocked = true })
    return !blocked
  }
  if (cardHints[id]?.claimWhenTagged && v.runner.tags) return false
  if (id !== 'degree_mill') return true
  let count = 0
  visitRig(v, () => count++)
  return count >= 2
}

// Counterstrike uses printed points. A converted asset, Film Critic
// or another direct addition to a score area is not a steal.
export function stolenLastTurn(v: View) {
  let points = 0, runner = v.active === 'runner'
  for (let i = (v.events?.length ?? 0) - 1; i >= 0; i--) {
    const e = v.events![i]
    if (e.kind === 'turn') {
      if (runner || e.side === 'runner') break
      runner = true
    }
    if (runner && e.kind === 'steal') points += cards[e.id]?.points ?? 0
  }
  return points
}

// Use the actual prevention menu and remaining damage. Resolve cheap
// interrupts before sacrificing an installed card or the entire grip.
export function historicalPrevention(x: Context, a: Action) {
  const { v } = x
  if (v.side !== 'runner') return
  const id = v.focus?.id, r = v.runner
  const host = cardHints[a.id!]?.hostInsteadOfSteal
  if (host && a.kind === 'ability' && (a.clickCost ?? host.clicks) === host.clicks && x.face(a.card)?.hosted?.length)
    return plan(48, 'Add an agenda to your score area')
  if (id === 'on_the_lam' && typeof a.mode === 'number' && !v.funding)
    return plan(a.mode * 5, 'Use the optional effect this card offers.')
  const hit = v.incomingDamage
  if (!hit || v.funding) return
  if (a.kind === 'select' && !a.pickPurpose && a.id) {
    const cost = ['citadel_sanctuary', 'sacrificial_clone', 'heartbeat'].includes(a.id) ? -1 :
      ['plascrete_carapace', 'jarogniew_mercs', 'net_shield'].includes(a.id) ? 10 : 1
    return plan(cost, 'Keep the grip intact against damage before the next draw.')
  }
  if (a.pickPurpose !== 'preventDamage') return
  const lethal = hit.amount > r.hand.length
  if (a.answer !== undefined && ['citadel_sanctuary', 'sacrificial_clone', 'heartbeat', 'monolith'].includes(id ?? '')) {
    const use = lethal || (hit.type === 'core' && id !== 'sacrificial_clone') ||
      (id === 'heartbeat' && v.rig.some(t => t.facedown || t.id === 'harbinger'))
    return plan(a.answer === use ? 12 : 0, use
      ? 'Keep the grip intact against damage before the next draw.'
      : 'Keep the cards already installed.')
  }
  if (typeof a.mode === 'number' && (id === 'feedback_filter' || id === 'caldera') && hit.type === 'net') {
    const need = Math.max(0, hit.amount + Number(!!v.run) - r.hand.length)
    const spare = Math.floor(Math.max(0, r.credits - 5) / 3)
    return plan(12 - Math.abs(Math.max(need, spare) - a.mode), 'Keep a card in reserve for net damage.')
  }
}
