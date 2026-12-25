import type { BoardEvent, DrawEvent, Face, Side, View } from '../../types.ts'
import { isAward } from './agendaFeedback.ts'

export const handAngle = (index: number, count: number) =>
  (index - (count - 1) / 2) * Math.min(3, 22 / count)

export const opponentAngle = (index: number, count: number) =>
  ((count - 1) / 2 - index) * Math.min(2.5, 10 / Math.max(1, count - 1))

export function sleeveTilt(index: number, count: number) {
  const angle = ((count - 1) / 2 - index) * Math.min(4, 16 / Math.max(1, count - 1))
  return { angle, rise: -(angle ** 2) / 8 }
}

export function drawnCards(event: DrawEvent, view: View, openFan = false) {
  if ((view.side !== event.side && !openFan) || !event.uids) return []
  const hand = new Map(view[event.side].hand.map(f => [f.uid, f]))
  return event.uids.flatMap(uid => {
    const face = hand.get(uid)
    return face?.id ? [face] : []
  })
}

export type Draw = { side: Side; count: number; cards: Map<string, Face> }
export type Redraw = Draw & { returned: Face[] }

function batch(draws: DrawEvent[], view: View, openFan: boolean): Draw {
  const cards = new Map(draws.flatMap(e => drawnCards(e, view, openFan)).map(f => [f.uid, f]))
  return { side: draws[0].side, cards, count: draws.reduce((sum, e) => sum + e.count, 0) }
}

// A single update can include both mulligans and the first mandatory draw.
// Only the draw directly following each mulligan replaces the opening hand.
export function drawBatches(events: BoardEvent[], before: View, view: View, openFan = false) {
  const redraws: Redraw[] = [], regular = new Map<Side, DrawEvent[]>()
  const me = view.side
  // The hit or award takes the foreground first. Only queue a follow-up
  // deal for cards drawn after it, never replay an earlier draw out of order.
  const first = events.findLastIndex(e => e.kind === 'damage' || isAward(e)) + 1
  // Older full-board recordings omit draw handles. Only the opening
  // deal guarantees all new cards entered the hand in draw order.
  const opening = new Map<Side, string[]>()
  if (before.phase === 'mulligan') for (const side of ['corp', 'runner'] as const) {
    if ((side !== me && !openFan) || !view[side].deckOrder) continue
    const deals = events.filter(e => e.kind === 'draw').filter(e => e.side === side)
    if (!deals.some(e => !e.uids)) continue
    const added = view[side].hand.filter(f => !before[side].hand.some(old => old.uid === f.uid))
    if (added.length === deals.reduce((n, e) => n + e.count, 0))
      opening.set(side, added.map(f => f.uid))
  }
  for (const [i, event] of events.entries()) {
    if (i < first || event.kind !== 'draw' || !event.count) continue
    const { side, count } = event, prior = events[i - 1]
    const deal = opening.has(side) ? { ...event, uids: opening.get(side)!.splice(0, count) } : event
    if (prior?.kind !== 'mulligan' || prior.side !== side || redraws.some(r => r.side === side)) {
      const group = regular.get(side)
      if (group) group.push(deal)
      else regular.set(side, [deal])
      continue
    }
    const visible = (side === view.side || openFan) && before[side].hand.every(f => f.id)
    // The lead and pin keep their handles. A shuffled copy dealt back to
    // the player has a fresh one, even if the title is the same.
    const returned = visible ? before[side].hand.filter(f => !view[side].hand.some(next => next.uid === f.uid)) : []
    const replacement = batch([deal], view, openFan)
    redraws.push({ ...replacement, returned: returned.length === count ? returned : [] })
  }
  // Umbrella can deal to both sides at once. Each gets a separate flight,
  // with faces only for the hand on the mat. Keep a hidden mandatory
  // draw out of the opening fan, and never substitute for a departed copy.
  const draws: Draw[] = []
  for (const [side, group] of regular) {
    if (redraws.length && side !== me && !openFan) continue
    const draw = batch(group, view, openFan)
    if (side !== me || draw.cards.size || view[side].hand.some(f => !f.id)) draws.push(draw)
  }
  return { redraws, draws }
}
