import { cards } from '../../catalog.ts'
import { advanceable, icePreview } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, iceFee, planBreak, supports } from '../encounters.ts'

// Estimate how often a facedown layer could be rezzed against a gap in
// this rig. With a candidate breaker, count only gaps it would cover.
// Actual installations need not be a random sample of the remaining ice.
export function uncoveredIceShare(x: Context, rezBudget: number, breaker?: string) {
  const opponent = x.opponent
  if (!opponent?.list) return
  let total = 0, uncovered = 0
  for (const id in opponent.list) {
    const card = cards[id]
    if (card.type !== 'ice') continue
    const copies = opponent.possible(id)
    if (!copies) continue
    total += copies
    if ((card.cost ?? 0) > rezBudget) continue
    const ice = { uid: '', id }
    if (breaker && !supports(breaker, ice)) continue
    if (!x.breakers.some(b => supports(b.id!, ice))) uncovered += copies
  }
  return total ? uncovered / total : 0
}

const coreIce = Object.entries(icePreview).flatMap(([id, ice]) => {
  const damage = ice?.subs.reduce((sum, sub) => sum + (sub.core ? sub.damage ?? 0 : 0), 0)
  return damage ? [{ id, uid: '', damage }] : []
})

// A breaker in grip or on the table is only an answer when the Runner
// can also fund its break. Wait if the permanent loss would be lethal
// on the next score and installing or banking first can avoid it.
export function risksHandLimit(x: Context, site: Server, room: number, rez: number, bank: number) {
  return !!x.opponent?.list && coreIce.some(ice => {
    if (ice.damage <= room || !x.opponent!.possible(ice.id) || iceFee(x, ice, site) > rez) return false
    const quote = planBreak(x, ice, site)
    if (quote.cost <= bank) return false
    return Number.isFinite(quote.cost) || x.v.runner.hand.some(f => classes[f.id!] && supports(f.id!, ice))
  })
}

// Advancement is evidence, not an identification. A funded,
// advanceable destroyer is dangerous even if most listed ice is covered.
export function risksPrograms(x: Context, site: Server, layer: Face, rez: number, bank: number) {
  if (!x.opponent?.list || !x.breakers.length || !layer.counters?.advancement) return false
  for (const id in x.opponent.list) {
    if (!advanceable.has(id) || !icePreview[id]?.subs.some(fx => fx.trash) || !x.opponent.possible(id)) continue
    const ice = { ...layer, id }
    if (iceFee(x, ice, site) <= rez && planBreak(x, ice, site).cost > bank) return true
  }
  return false
}
