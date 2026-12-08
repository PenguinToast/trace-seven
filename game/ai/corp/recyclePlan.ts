import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, left, spec, stealValue } from '../shared.ts'
import { centralAccesses } from './agendaRisk.ts'
import { scoringDefense } from './defense.ts'

// Compare the exposure of a particular agenda after the shuffle. A listed
// event adds pressure, but its extra accesses aren't guaranteed.
function exposure(x: Context, id: 'hq' | 'rd' | 'archives', size: number) {
  const site = x.server(id)
  if (!site || !size) return 0
  const defense = scoringDefense(x, site, x.v.corp.credits)
  if (defense.stop || defense.tax > x.v.runner.credits + 3) return 0
  if (id === 'archives') return 1
  const extra = id === 'hq' ? x.strategy.repeatHQ : x.strategy.repeatRD
  return Math.min(1, (centralAccesses(x.v, site) + extra) / size)
}

// Use the same payment for the scoring forecast and both selection menus.
// Pending selections stay in their original zones until the group moves.
export function recyclingPlan(x: Context, agenda: Face, capacity: number) {
  const { corp: c, runner: r } = x.v
  const limit = Math.max(0, Math.min(capacity, left(agenda)))
  const eligible = (f: Face) => f.uid !== agenda.uid && isAgenda(f)
  const archives = c.discard.filter(t => t.facedown && eligible(t))
  const hand = c.hand.filter(eligible)
  const count = Math.min(limit, archives.length + hand.length)
  const slots = Math.max(0, count - archives.length)
  const points = (f: Face) => stealValue(f.id!)
  const need = r.goal - r.points
  if (count && archives.length > count) {
    // Leaving a winning pile in open Archives can be worse than
    // reshuffling the large agenda for a random R&D access.
    const clear = archives.some(t => stealValue(t.id!, true) >= need) && exposure(x, 'archives', archives.length)
    archives.sort((a, b) => clear ? stealValue(b.id!, true) - stealValue(a.id!, true) : points(a) - points(b))
  }
  if (slots && hand.length > slots) {
    const size = c.hand.length - Number(c.hand.some(f => f.uid === agenda.uid)) - slots
    const hide = hand.some(t => points(t) >= need) && exposure(x, 'hq', size) > exposure(x, 'rd', c.deck + count)
    const bonus = cardHints[agenda.id!]?.drawForAgenda
    const keep = bonus && hand.find(t => (spec(t).points ?? 0) <= bonus)
    hand.sort((a, b) => Number(a === keep) - Number(b === keep) ||
      (hide ? points(b) - points(a) : points(a) - points(b)))
  }
  return { fromArchives: archives.slice(0, count), fromHand: hand.slice(0, slots) }
}
