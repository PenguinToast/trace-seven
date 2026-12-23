import { cards } from '../../catalog.ts'
import { hostMoves } from '../../logEvents.ts'
import type { BoardEvent, EventRef, Face, Side, View } from '../../types.ts'
import { recordedMotion } from './statFeedback.ts'

// Earlier recordings omit the sleeve. Use the immediate host only
// when there is no ownership information about the attachment.
export function hostedOwner(face: Face, parent: Face, fallback: Side = 'runner'): Side {
  return cards[face.id ?? '']?.side ?? face.hostedSide ??
    cards[parent.id ?? '']?.side ?? parent.hostedSide ?? fallback
}

export function hostedRows(parent: Face) {
  const rows: { face: Face; parent: Face }[] = []
  function visit(host: Face) {
    for (const face of host.hosted ?? []) {
      rows.push({ face, parent: host })
      if (face.hosted) visit(face)
    }
  }
  visit(parent)
  return rows
}

function roots(view: View) {
  return [...view.rig, ...view.servers.flatMap(s => [...s.root, ...s.ice]), ...view.corp.scored, ...view.runner.scored]
    .filter(f => f.hosted?.length)
}

// Both the log and the flight use the last destination of the physical
// copy. A position-only change can show a landing, but has no log owner.
export function hostChanges(before: View, after: View, events: BoardEvent[], consecutive: boolean) {
  const arrivals = new Map<string, { root: Face; face: Face; parent: Face; at?: number; event?: EventRef; handUid?: string }>()
  const moves = hostMoves(before, after, events)
  const recorded = recordedMotion(after, consecutive)
  if (recorded && !moves.size) return arrivals
  const previous = recorded ? undefined : new Map(roots(before).flatMap(root =>
    hostedRows(root).map(({ face, parent }) => [face.uid, parent.uid] as const)))
  for (const root of roots(after)) for (const { face, parent } of hostedRows(root)) {
    const move = moves.get(face.uid)
    if (move?.host === parent.uid) arrivals.set(face.uid, { root, face, parent, at: move.at, event: move.event, handUid: move.handUid })
    else if (previous && previous.get(face.uid) !== parent.uid) arrivals.set(face.uid, { root, face, parent })
  }
  return arrivals
}
