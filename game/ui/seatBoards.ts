import type { Snapshot } from '../protocol.ts'

// Every tab gets updates for all of the player's seats. Keep the table being
// watched and the latest arrival (a deal may arrive just before navigation).
// Opening any older table already requests a fresh snapshot from the server.
export function receiveBoard(boards: Record<string, Snapshot>, watched: string | undefined, incoming: Snapshot) {
  const { id, revision } = incoming.brief
  const prev = boards[id]
  if (prev?.brief.revision > revision) return boards

  // Chat and votes keep selections intact. Switching out of a guided lesson
  // or changing private timing preferences can change the view at this revision.
  const sameView = prev?.brief.revision === revision && prev.openHands === incoming.openHands &&
    prev.view.holding === incoming.view.holding && prev.view.manualWindows === incoming.view.manualWindows &&
    prev.view.manualFunding === incoming.view.manualFunding &&
    prev.view.prepared === incoming.view.prepared &&
    prev.view.nextAction?.key === incoming.view.nextAction?.key &&
    JSON.stringify(prev.view.turnPasses) === JSON.stringify(incoming.view.turnPasses) &&
    JSON.stringify(prev.view.stops) === JSON.stringify(incoming.view.stops)
  const next = { [id]: sameView ? { ...incoming, view: prev.view } : incoming }
  if (watched && watched !== id && Object.hasOwn(boards, watched)) next[watched] = boards[watched]
  return next
}
