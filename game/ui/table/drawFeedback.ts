import type { BoardEvent, DrawEvent, Face, Side, View } from '../../types.ts'
import { isAward } from './agendaFeedback.ts'

export const handAngle = (index: number, count: number) =>
  (index - (count - 1) / 2) * Math.min(3, 22 / count)

export function drawnCards(event: DrawEvent, view: View) {
  if (view.side !== event.side || !event.uids) return []
  const hand = new Map(view[event.side].hand.map(f => [f.uid, f]))
  return event.uids.flatMap(uid => {
    const face = hand.get(uid)
    return face?.id ? [face] : []
  })
}

export type Draw = { side: Side; count: number; cards: Map<string, Face> }
export type Redraw = Draw & { returned: Face[] }

function batch(draws: DrawEvent[], view: View): Draw {
  const cards = new Map(draws.flatMap(e => drawnCards(e, view)).map(f => [f.uid, f]))
  return { side: draws[0].side, cards, count: draws.reduce((sum, e) => sum + e.count, 0) }
}

// A single update can include both mulligans and the first mandatory draw.
// Only the draw directly following each mulligan replaces the opening hand.
export function drawBatches(events: BoardEvent[], before: View, view: View) {
  const redraws: Redraw[] = [], regular = new Map<Side, DrawEvent[]>()
  const me = view.side
  // The hit or award takes the foreground first. Only queue a follow-up
  // deal for cards drawn after it, never replay an earlier draw out of order.
  const first = events.findLastIndex(e => e.kind === 'damage' || isAward(e)) + 1
  // Older full-board recordings omit draw handles. Only the opening
  // deal guarantees all new cards entered the hand in draw order.
  const opening = before.phase === 'mulligan' && view[me].deckOrder &&
    events.some(e => e.kind === 'draw' && e.side === me && !e.uids)
    ? view[me].hand.filter(f => !before[me].hand.some(old => old.uid === f.uid)).map(f => f.uid) : []
  const complete = opening.length > 0 &&
    opening.length === events.reduce((n, e) => n + (e.kind === 'draw' && e.side === me ? e.count : 0), 0)
  for (const [i, event] of events.entries()) {
    if (i < first || event.kind !== 'draw' || !event.count) continue
    const { side, count } = event, prior = events[i - 1]
    const deal = complete && side === me ? { ...event, uids: opening.splice(0, count) } : event
    if (prior?.kind !== 'mulligan' || prior.side !== side || redraws.some(r => r.side === side)) {
      const group = regular.get(side)
      if (group) group.push(deal)
      else regular.set(side, [deal])
      continue
    }
    const visible = side === view.side && before[side].hand.every(f => f.id)
    // The lead and pin keep their handles. A shuffled copy dealt back to
    // the player has a fresh one, even if the title is the same.
    const returned = visible ? before[side].hand.filter(f => !view[side].hand.some(next => next.uid === f.uid)) : []
    const replacement = batch([deal], view)
    redraws.push({ ...replacement, returned: returned.length === count ? returned : [] })
  }
  // Umbrella can deal to both sides at once. Each gets a separate flight,
  // with faces only for the hand on the mat. Keep a hidden mandatory
  // draw out of the opening fan, and never substitute for a departed copy.
  const draws: Draw[] = []
  for (const [side, group] of regular) {
    if (redraws.length && side !== me) continue
    const draw = batch(group, view)
    if (side !== me || draw.cards.size || view[side].hand.some(f => !f.id)) draws.push(draw)
  }
  return { redraws, draws }
}
