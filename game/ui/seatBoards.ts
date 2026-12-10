import { sameJSON } from '../engine/playbackDelta.ts'
import type { Snapshot } from '../protocol.ts'

// Every tab gets updates for all of the player's seats. Keep the table being
// watched and the latest arrival (a deal may arrive just before navigation).
// Opening any older table already requests a fresh snapshot from the server.
export function receiveBoard(boards: Record<string, Snapshot>, watched: string | undefined, incoming: Snapshot) {
  const { id, revision } = incoming.brief
  const prev = boards[id]
  if (prev?.brief.revision > revision) return boards

  // Keep selections through chat and votes. A new server can also change the
  // visible cards or reissue the choices without advancing the revision.
  const sameView = prev?.brief.revision === revision && prev.openHands === incoming.openHands &&
    sameJSON(prev.view, incoming.view)
  const next = { [id]: sameView ? { ...incoming, view: prev.view } : incoming }
  if (watched && watched !== id && Object.hasOwn(boards, watched)) next[watched] = boards[watched]
  return next
}
