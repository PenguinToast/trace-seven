import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, isAgenda, left, plan, skip } from '../shared.ts'
import { scoringBlocked, scoringPoints } from './scoring.ts'

const shutdown = 'power_shutdown', diagnostics = 'accelerated_diagnostics'
const jackson = 'jackson_howard', shipment = 'shipment_from_sansan'
const finish = 'Use this accelerator to finish the agenda before the Runner has another turn.'

// Only empty R&D for the last points. Jackson can return three operations
// in any order. Diagnostics plays all the Shipments without spending
// their additional clicks. Count copies, never inspect the shuffled deck.
export function diagnosticsScore(x: Context, a: Action, f?: Face) {
  const { v } = x, { corp: c, decklist: d, focus } = v
  if (x.easy || !d?.[shutdown] || !d[diagnostics] || !d[jackson] || !d[shipment] ||
      v.active !== 'corp' || v.run || !c.points) return
  const sites = x.roots.filter(isAgenda)

  if (sites.length > 1) return
  const agenda = (sites.length ? sites : c.hand).find(t =>
    isAgenda(t) && c.points + scoringPoints(x, t) >= c.goal && !scoringBlocked(x, t, !sites.length))
  if (!agenda || !left(agenda)) return
  const need = Math.ceil(left(agenda) / 2)
  if (need > 3) return
  if (focus?.id === diagnostics && sites.length && f?.id === shipment) return plan(60, finish)
  if (!has(c.hand, diagnostics)) return
  const count = (pile: Face[]) => pile.filter(t => t.id === shipment).length
  const copies = d[shipment] - count(c.hand) - count(c.other)
  if (copies < need) return
  const install = !sites.length
  if (!install && focus?.id === jackson && !c.deck && a.kind === 'select' && !a.trigger)
    return !f?.selected && f?.id === shipment ? plan(60, finish) : skip
  const root = x.roots.find(t => t.id === jackson && !t.suppressed)
  if (!install && focus?.id === shutdown && root?.rezzed && c.clicks >= 1 &&
      a.mode === c.deck && c.credits >= 1) return plan(60, finish)
  if (v.phase !== 'action') return

  // Once Jackson shuffles, every card left in R&D is in reach.
  if (c.deck && c.deck <= 3 && copies - count(c.discard) >= need) {
    if (!install && a.kind === 'play' && f?.id === diagnostics) return plan(60, finish)
    if (install && c.clicks >= 2 && c.credits >= 1 && f === agenda && a.server === 'new')
      return plan(48, finish)
    return
  }
  if (c.deck && !has(c.hand, shutdown)) return
  if (!root) {
    if (f?.id === jackson && a.kind === 'play' && a.server === 'new') return plan(13, finish)
    return
  }
  if (!root.rezzed && a.kind === 'rez' && f === root) return plan(16, finish)
  if (!root.rezzed || c.clicks < 1 + Number(install) + Number(!!c.deck) ||
      c.credits < (c.deck ? 2 : 1)) return
  if (c.deck && !v.actions.some(t => t.kind === 'play' && t.id === shutdown)) return
  if (install) {
    if (f === agenda && a.kind === 'play' && a.server === 'new') return plan(49, finish)
    return
  }
  if (c.deck && a.kind === 'play' && f?.id === shutdown) return plan(50, finish)
  if (!c.deck && a.kind === 'ability' && a.abilityMode === 'shuffle' && f === root)
    return plan(60, finish)
}
