import { sameJSON } from '../engine/playbackDelta.ts'
import type { Snapshot } from '../protocol.ts'

// A reveal may disappear from the next board while its animation or log
// is still on screen. Remember only design codes this perspective received.
// Never carry them to another branch or a more restricted view.
export function rememberPrintings(prev: Snapshot | undefined, next: Snapshot): Snapshot {
  const known = prev?.printings
  if (!prev || !known || !next.printings || prev.brief.id !== next.brief.id ||
    prev.brief.branch !== next.brief.branch || prev.brief.side !== next.brief.side ||
    prev.brief.revision > next.brief.revision || prev.perspective !== next.perspective ||
    prev.admin !== next.admin || !!prev.spectator !== !!next.spectator ||
    prev.openHands !== next.openHands || !!prev.opponentDecklist !== !!next.opponentDecklist) return next
  const changed = Object.entries(next.printings).some(([id, code]) => known[id] !== code)
  return { ...next, printings: changed ? { ...known, ...next.printings } : known }
}

// Every tab gets updates for all of the player's seats. Keep the table being
// watched and the latest arrival (a deal may arrive just before navigation).
// Opening any older table already requests a fresh snapshot from the server.
export function receiveBoard(boards: Record<string, Snapshot>, watched: string | undefined, incoming: Snapshot) {
  const { id, revision } = incoming.brief
  const prev = boards[id]
  if (prev?.brief.revision > revision) return boards

  incoming = rememberPrintings(prev, incoming)
  // Keep selections through chat and votes. A new server can also change the
  // visible cards or reissue the choices without advancing the revision.
  const sameView = prev?.brief.revision === revision && prev.openHands === incoming.openHands &&
    sameJSON(prev.view, incoming.view)
  const next = { [id]: sameView ? { ...incoming, view: prev.view } : incoming }
  if (watched && watched !== id && Object.hasOwn(boards, watched)) next[watched] = boards[watched]
  return next
}
