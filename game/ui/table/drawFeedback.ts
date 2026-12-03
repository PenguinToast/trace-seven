import type { BoardEvent, DrawEvent, Face, Side, View } from '../../types.ts'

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
  const redraws: Redraw[] = [], draws: DrawEvent[] = []
  const me = view.side
  // Full-board recordings show both hands, but their draw events omit
  // private handles. The opening deal appends new cards in draw order.
  const opening = before.phase === 'mulligan' && view[me].deckOrder
    ? view[me].hand.filter(f => !before[me].hand.some(old => old.uid === f.uid)).map(f => f.uid) : []
  const complete = opening.length > 0 &&
    opening.length === events.reduce((n, e) => n + (e.kind === 'draw' && e.side === me ? e.count : 0), 0)
  for (const [i, event] of events.entries()) {
    if (event.kind !== 'draw') continue
    const { side, count } = event, prior = events[i - 1]
    const deal = complete && side === me ? { ...event, uids: opening.splice(0, count) } : event
    if (prior?.kind !== 'mulligan' || prior.side !== side || !count || redraws.some(r => r.side === side)) {
      draws.push(deal)
      continue
    }
    const visible = side === view.side && before[side].hand.every(f => f.id)
    // The lead and pin keep their handles. A shuffled copy dealt back to
    // the player has a fresh one, even if the title is the same.
    const returned = visible ? before[side].hand.filter(f => !view[side].hand.some(next => next.uid === f.uid)) : []
    const replacement = batch([deal], view)
    redraws.push({ ...replacement, returned: returned.length === count ? returned : [] })
  }
  // Outside the opening, show one deal and prefer our own hand. A hidden
  // mandatory draw shouldn't compete with the player's new opening hand.
  const ours = draws.filter(e => e.side === me)
  const ordinary = ours.length || redraws.length ? ours : draws.filter(e => e.side === draws[0].side)
  const draw = ordinary.length ? batch(ordinary, view) : undefined
  return { redraws, draw: draw?.side === view.side && !draw.cards.size ? undefined : draw }
}
