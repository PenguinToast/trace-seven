import type { BoardEvent, Face, RevealEvent, SabotageEvent, Side, TrashEvent, View } from '../../types.ts'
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

export type DiscardMove = ZoneMove & { id?: string }

export type RevealedCard = {
  id: string
  from: RevealEvent['from']
  move?: ZoneMove
}

// A breach can finish before either seat gets another decision. Use the
// flip receipts, never a rise in the number of visible discards. Even the
// Corp and full-information replay must use the newly public surfaces.
export function archivesFlips(view: View) {
  const flipped = view.statChanges?.filter(c => c.stat === 'faceup' && c.side === 'corp' &&
    c.from === 0 && c.to === 1 && c.cause.kind === 'rule' && c.cause.rule === 'breach-archives')
  if (!flipped?.length) return
  const slots = new Set(flipped.map(c => c.uid))
  // A reaction may already have moved one of these copies. Use the
  // public printings captured at the breach, never their new locations.
  const group = view.archivesRevealed
  if (group?.length && group.every(f => slots.has(f.uid))) return group
  const faces = view.corp.discard.filter(f => slots.has(f.uid) && f.id && !f.facedown)
  // A subsequent move or an older recording may leave holes. Don't
  // substitute an identical printing or report a partial flip count.
  if (faces.length === flipped.length) return faces
}

// Inspection outlives the animation. Older recordings have only the
// decision's visibility changes, which expire after that single step.
export function latestArchivesFlips(view: View): Face[] | undefined {
  return view.archivesRevealed ?? archivesFlips(view)
}

// Only the Corp and full-information views have this receipt's printings.
// Match the HQ prefix against handles that actually left the hand. A
// duplicate still in HQ or an identical printing in R&D is never a source.
export function sabotagedHQ(events: (SabotageEvent | TrashEvent)[], before: Face[], after: Face[]) {
  const ids = events.flatMap(e => e.kind === 'sabotage' ? e.ids?.slice(0, e.hq) ?? [] : [])
  if (!ids.length) return []
  const gone = before.filter(f => f.id && !after.some(c => c.uid === f.uid) &&
    !events.some(e => e.kind === 'trash' && e.uid === f.uid))
  // A combined step can move other copies. If the receipt does not
  // account for all departures of a title, keep that loss anonymous.
  return gone.filter(f => gone.filter(c => c.id === f.id).length === ids.filter(id => id === f.id).length)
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
export function zoneMoves(events: BoardEvent[], before: View, after: View, openFan = false, publicEvents?: ReadonlySet<BoardEvent>) {
  const moves: ZoneMove[] = [], discards: DiscardMove[] = [], reveals: RevealedCard[] = []
  for (const [index, e] of events.entries()) {
    // Keep the original indices for linked single-card arrivals.
    if (publicEvents?.has(e)) continue
    if (e.kind === 'reveal' && e.ids) {
      for (const id of e.ids) reveals.push({ id, from: e.from })
    } else if (e.kind === 'return') {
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
      const move: ZoneMove = { side, from, destination,
        uid: from === 'hand' && (side === before.side || openFan) ? handUid : undefined,
        handUid: destination === 'hand' && (side === after.side || openFan) ? handUid : undefined }
      // Magdalene can pause for an install before the discard count
      // reaches the log. Follow the actual moves once, in selection order.
      if (e.kind === 'transfer' && from === 'hand' && destination === 'discard') {
        // Archives receives backs even in an open-hand Runner replay.
        // The short flight used alongside a higher-priority reveal
        // mustn't pick up the face from a named HQ slot either.
        const uid = side === 'corp' && before.side === 'runner' ? undefined : move.uid
        discards.push({ ...move, uid, id: e.id })
        continue
      }
      moves.push(move)
      // The server alone can identify the physical copy. A multi-card
      // reveal followed by a private choice must stay two separate events.
      const prior = events[index - 1]
      if (e.revealed && destination === 'hand' && prior?.kind === 'reveal' && prior.ids?.length === 1)
        reveals.at(-1)!.move = move
    }
  }
  if (before !== after) scoreMoves(events, before, after, moves)
  return { transfers: moves, discards, reveals }
}
