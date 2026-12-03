import type { BoardEvent, Face, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { extraPile, type PileZone } from './piles.ts'

export type ZoneMove = {
  side: Side
  from: PileZone | 'board'
  destination: PileZone
  uid?: string
  handUid?: string
  face?: Face
}

// A card can enter a score area without being scored or stolen. Only
// follow an unchanged handle in the viewer's prior position. In particular
// the opponent's hidden hand placeholders are never card identifiers.
function scoreMoves(events: BoardEvent[], before: View, after: View, moves: ZoneMove[]) {
  for (const side of sides) {
    for (const face of after[side].scored) {
      const same = (f: Face) => f.uid === face.uid
      if (before[side].scored.some(same) || events.some(e => e.kind === 'play' && e.uid === face.uid)) continue
      const from = before[before.side].hand.some(same) ? 'hand'
        : before[side].discard.some(same) ? 'discard'
        : before[side].other.some(f => same(f) && extraPile(f) === 'aside') ? 'aside'
        : before.rig.some(same) || before.servers.some(s => s.root.some(same) || s.ice.some(same)) ? 'board'
        : undefined
      if (from) moves.push({ side, from, destination: 'score', uid: face.uid, face })
    }
  }
}

// The engine reports ordinary pile transfers separately from draws, trash,
// installs, plays and shuffles. Never pair a disappearing card with a new
// one by title or pile size. A recovery can leave the discard count unchanged.
export function zoneMoves(events: BoardEvent[], before: View, after: View) {
  const moves: ZoneMove[] = []
  for (const e of events) {
    if (e.kind === 'return') {
      moves.push({ side: e.side, from: 'board', destination: e.destination, uid: e.uid, handUid: e.handUid })
    } else if (e.kind === 'aside' && e.from) {
      // A batch can be reported by one line or by a line for each card.
      // Show a single transfer only if a set-aside pile survives the step.
      if (!moves.some(m => m.side === e.side && m.destination === 'aside') &&
          after[e.side].other.some(f => extraPile(f) === 'aside' && !before[e.side].other.some(p => p.uid === f.uid)))
        moves.push({ side: e.side, from: e.from, destination: 'aside' })
    } else if (e.kind === 'recover' || e.kind === 'transfer') {
      const { side, handUid } = e
      const from = e.kind === 'recover' ? 'discard' : e.from
      const destination = e.kind === 'recover' ? 'hand' : e.destination
      moves.push({ side, from, destination,
        uid: from === 'hand' && side === before.side ? handUid : undefined,
        handUid: destination === 'hand' && side === after.side ? handUid : undefined })
    }
  }
  if (before !== after) scoreMoves(events, before, after, moves)
  return moves
}
