import type { Game, Piece } from '../../api.ts'
import { routes, type Route } from '../../approach.ts'
import { def } from '../../pieces.ts'
import { central } from '../../state.ts'

// No trigger has fired yet. Preview only the public costs and access bonuses
// that can still apply on this path. A follow-up breach has a fresh run state.
function centralCost(g: Game, route: Route, server: string, price: number, followUp = false) {
  const r = g.run!, hq = server === 'hq'
  const available = hq ? g.corp.hand.length : g.corp.deck.length
  if (!available || !price) return 0
  const success = !followUp && route.success ? route.approach : undefined
  const rig = g.activeCards('runner')
  let n = followUp ? 1 : 1 + r.extra + (r.flags['bonus:' + server] || 0)
  if (!followUp || !['hq', 'rd'].includes(route.breach ?? '')) n += g.flags.nextMainAccess ?? 0
  n += g.heistEffects?.extraAccess(g, server) ?? 0
  const tagged = !!g.runner.tags || rig.some(p =>
    (p.id === 'rotary' && def(p).on?.breach) || (success === 'hq' && p.id === 'eye_for_an_eye' && def(p).on?.success))
  const path = { server, success, followUp, tagged }
  let multi = 0
  const paid = []
  for (const p of rig) {
    const d = def(p)
    if (d.extraOnMultiAccess && !hq) multi++
    const bonus = d.accessBonus?.(g, p, path)
    if (typeof bonus === 'number') n += bonus
    else if (bonus) paid.push(bonus)
  }
  // Spend only for accesses that can still reach another card.
  const limit = !followUp && g.mod('oneOtherAccess', undefined, 'corp') ? 1 : available
  let cost = 0
  for (const bonus of paid) {
    if (n >= limit) break
    n += bonus.cards
    cost += bonus.cost
  }
  if (n > 1) n += multi
  return Math.min(limit, Math.max(0, n)) * price + cost
}

function routeCost(g: Game, route: Route) {
  const { approach, breach, single, followUpHQ } = route
  const r = g.run!, steal = !r.flags.noSteal, trash = !r.flags.noTrash
  // Six covers every printed trash price. Bellona costs five before taxes.
  // Never pass an unrevealed card to a modifier that could inspect its type.
  const unknown = (agenda: boolean, p?: Piece) => Math.max(trash ? 6 : 0,
    agenda && steal ? 5 + g.mod('stealCost', p) : 0)
  const rootCost = (p: Piece, agenda: boolean) => {
    if (r.flags.onlyAccess && !r.flags['only:' + p.uid]) return 0
    if (!p.rezzed && !p.faceup) return unknown(agenda, p)
    if (p.card.type === 'agenda')
      return agenda && steal ? g.mod('stealCost', p) + (def(p).stealFee?.(g, p) ?? 0) : 0
    return trash && p.card.trash != null ? Math.max(0, p.card.trash + g.mod('trashCost', p)) : 0
  }
  let cost = 0
  const site = g.servers.find(s => s.id === approach)
  for (const p of site?.root ?? []) {
    if (p.rezzed) cost += def(p).approachToll?.(g, p) ?? 0
  }
  if (single === 'pinhole') {
    let highest = 0
    for (const s of g.servers) if (s.id !== approach)
      for (const p of s.root) highest = Math.max(highest, rootCost(p, false))
    cost += highest
  }
  if (single === 'khusyuk') cost += unknown(true)
  if (breach) {
    const target = g.servers.find(s => s.id === breach)
    for (const p of target?.root ?? []) cost += rootCost(p, !central(breach))
    if (breach === 'archives' && steal && !r.flags.onlyAccess) {
      for (const p of g.corp.discard) {
        if (!p.faceup) cost += 5 + g.mod('stealCost')
        else if (p.card.type === 'agenda') cost += rootCost(p, true)
      }
    } else if ((breach === 'hq' || breach === 'rd') && !r.flags.onlyAccess)
      cost += centralCost(g, route, breach, unknown(true))
  }
  if (followUpHQ) {
    // Run credits expire before Virtuoso's extra breach.
    const hq = g.servers.find(s => s.id === 'hq')!
    const extra = centralCost(g, route, 'hq', Math.max(6, 5 + g.mod('stealCost')), true) +
      hq.root.reduce((sum, p) => sum + (p.rezzed ? p.card.trash ?? 0 : 6), 0)
    if (extra) cost = Math.max(cost, r.credits) + extra
  }
  return cost
}

export function needsAccessCredits(g: Game) {
  if (g.flags.freezePool || g.flags.noSpend) return false
  const funds = g.money('runner')
  // Alternative destinations are mutually exclusive.
  return routes(g).some(route => routeCost(g, route) > funds)
}
