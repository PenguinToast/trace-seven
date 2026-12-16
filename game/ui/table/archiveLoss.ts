import { msg } from '../../engine/messages.ts'
import type { SabotageEvent, Side, TrashEvent } from '../../types.ts'

export type ArchiveLoss = { id: string; facedown: boolean }

export function archiveVisibility(facedown: boolean) {
  return msg(facedown ? 'Facedown · Corp only' : 'Faceup · Both players')
}

// Read the viewer's receipt at the instant of trashing. A later Archives
// breach can turn a card up, and a reaction can remove it in the same step.
// Older receipts without the orientation keep their original trash effect.
export function rdFacedown(event: SabotageEvent | TrashEvent, side: Side) {
  if (side !== 'corp') return
  if (event.kind === 'sabotage') {
    if (event.rd && event.ids?.length === event.hq + event.rd) return true
  } else if (event.side === 'corp' && event.zone === 'deck' && !event.removed && event.id)
    return event.facedown
}

export function rdLosses(event: SabotageEvent | TrashEvent, side: Side): ArchiveLoss[] {
  const facedown = rdFacedown(event, side)
  if (facedown === undefined) return []
  const ids = event.kind === 'sabotage' ? event.ids!.slice(event.hq) : [event.id!]
  return ids.map(id => ({ id, facedown }))
}
