import type { BoardEvent, DrawEvent, Face, Side, View } from '../../types.ts'

export function drawnCards(event: DrawEvent, view: View) {
  if (view.side !== event.side || !event.uids) return []
  const hand = new Map(view[event.side].hand.map(f => [f.uid, f]))
  return event.uids.flatMap(uid => {
    const face = hand.get(uid)
    return face?.id ? [face] : []
  })
}

export type Draw = { side: Side; count: number; cards: Map<string, Face> }

// Several draws can resolve before the next decision. Prefer our own
// hand, and never reconstruct a face from an opponent's hand or a pile.
export function drawBatch(events: BoardEvent[], view: View): Draw | undefined {
  const draws = events.filter(e => e.kind === 'draw')
  if (!draws.length) return
  const side = draws.some(e => e.side === view.side) ? view.side : draws[0].side
  const batch = draws.filter(e => e.side === side)
  const cards = new Map(batch.flatMap(e => drawnCards(e, view)).map(f => [f.uid, f]))
  if (side === view.side && !cards.size) return
  return { side, cards, count: batch.reduce((sum, e) => sum + e.count, 0) }
}
