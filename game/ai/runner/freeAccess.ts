import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import { accessReactions, accessResult } from './accessResult.ts'
import { closeRun, type Boundary } from './boundary.ts'
import { accessWidth } from './closing.ts'

// Both exits must be offered at the same movement. Learning what's in
// Archives can't make the actual next HQ access worse, even if it changes
// our estimate of that access. Check every possible title for downside.
// If each card either ends the game or leaves all resources untouched,
// this holds for the whole pile in any order, without sampling its contents.
export function freeAccess(jack: Boundary, success: Boundary): boolean {
  if (jack.kind !== 'jack' || success.kind !== 'access' || jack.site !== success.site) return false
  const { x, site, via, budget } = success, { v } = x
  const server = x.server(site)!
  if (server.root.length || via || success.choices?.length) return false
  const archives = site === 'archives'
  if (!archives && site !== 'hq' && site !== 'rd') return false
  const reactions = accessReactions(x)
  if (reactions.some(h => h?.boundaryListener && !h.runEntry)) return false

  const through = closeRun(success)?.v.runner, back = closeRun(jack)?.v.runner
  if (!through || !back || through.credits < back.credits || through.clicks < back.clicks ||
      through.hand.length < back.hand.length || through.handSize < back.handSize ||
      (through.tags ?? 0) > (back.tags ?? 0) || budget.runCredits < jack.budget.runCredits) return false

  const seen = new Map<string, Face>()
  let blind: Face | undefined
  if (archives) {
    for (const f of v.corp.discard) {
      const id = f.id ?? f.seenId
      if (id) seen.set(id, { ...f, id })
      else blind = f
    }
  } else {
    // Additional optional payments or trash decisions can depend on
    // earlier reveals. Only Archives batches are order-independent here.
    if (accessWidth(x, server, via, budget) !== 1) return false
    const hq = site === 'hq'
    const known = hq ? x.opponent?.held ?? [] : x.rd?.slice(0, 1) ?? []
    for (const id of known) if (id) seen.set(id, { id, uid: 'central' })
    if (known.filter(Boolean).length < (hq ? v.corp.hand.length : Math.min(1, v.corp.deck)))
      blind = { uid: 'central' }
  }
  if (blind) {
    const o = x.opponent
    if (!o?.list) return false
    let possible = false
    for (const id of Object.keys(o.list)) {
      if (o.possible(id) <= 0) continue
      possible = true
      if (!seen.has(id)) seen.set(id, { ...blind, id })
    }
    if (!possible) return false
  }
  let inert = false
  for (const [id, card] of seen) {
    if (archives && cards[id]?.type !== 'agenda' && !cardHints[id]?.accessEffect) {
      if (inert) continue
      inert = true
    }
    const hit = accessResult(success, card, 0, reactions)
    if (!hit) return false
    if (hit.boundary.x.v.runner.points >= v.runner.goal) continue
    if (hit.kind !== 'leave' || hit.boundary.budget.hand !== budget.hand) return false
  }
  return seen.size > 0
}
