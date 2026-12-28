import { msg } from '../../engine/messages.ts'
import type { DamageHit, SabotageEvent, Side, TrashEvent } from '../../types.ts'

export type CardLoss = { id: string; facedown: boolean }

// Read the committed move. Another effect may already have moved the card again.
export function trashDestination(event: TrashEvent) {
  return event.removed ? 'removed' : event.destination ?? 'discard'
}

export function lossVisibility(facedown: boolean) {
  return msg(facedown ? 'Facedown · Corp only' : 'Faceup · Both players')
}

// Read the viewer's receipt at the instant of trashing. A later Archives
// breach can turn a card up, and a reaction can remove it in the same step.
// Older receipts without the orientation keep their original trash effect.
export function rdFacedown(event: SabotageEvent | TrashEvent, side: Side) {
  if (side !== 'corp') return
  if (event.kind === 'sabotage') {
    if (event.rd && event.ids?.length === event.hq + event.rd) return true
  } else if (event.side === 'corp' && event.zone === 'deck' && trashDestination(event) === 'discard' && event.id)
    return event.facedown
}

export function rdLosses(event: SabotageEvent | TrashEvent, side: Side): CardLoss[] {
  const facedown = rdFacedown(event, side)
  if (facedown === undefined) return []
  const ids = event.kind === 'sabotage' ? event.ids!.slice(event.hq) : [event.id!]
  return ids.map(id => ({ id, facedown }))
}

// Damage makes these titles public, even if an immediate reaction moves a
// card again. Never use Grip handles or reconstruct a loss from the Heap.
export function gripLosses(hits: readonly DamageHit[]): CardLoss[] {
  return hits.flatMap(hit => hit.lost.map(({ id }) => ({ id, facedown: false })))
}

export function damageCut({ type }: DamageHit) {
  return type === 'net' || type === 'meat' ? type : undefined
}

// An anonymous fan has one blade. Use only the current loss receipts,
// without assigning public titles to specific sleeves or earlier hits.
export function sharedDamageCut(hits: readonly DamageHit[]) {
  const first = hits.find(hit => hit.lost.length)
  if (first && hits.every(hit => !hit.lost.length || hit.type === first.type))
    return damageCut(first)
}
