import { joinMessages, msg } from '../../engine/messages.ts'
import type { BoardEvent, Face, TrashEvent } from '../../types.ts'

export type Award = Extract<BoardEvent, { kind: 'score' | 'steal' | 'addToScore' }>
export const isAward = (event: BoardEvent): event is Award =>
  event.kind === 'score' || event.kind === 'steal' || event.kind === 'addToScore'

// The Runner's focus identifies the copy *before* a steal or paid trash. On the
// next access the same temporary handle can point at a different card.
export function departingHQ(event: Award | TrashEvent, hand: Face[], focus?: Face) {
  if (event.from !== 'hq' || !event.id) return
  if (event.kind !== 'steal' && !(event.kind === 'trash' && event.side === 'corp' && event.zone === 'hand')) return
  const exact = hand.find(f => f.uid === event.uid && f.id === event.id)
  if (exact) return exact
  if (focus?.id === event.id && focus.uid.startsWith('seen-'))
    return hand.find(f => f.uid === focus.uid && f.id === event.id)
}

export function agendaPointMessage(n: number) {
  const amount = (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n)
  return msg(Math.abs(n) === 1 ? '{0} point' : '{0} points', amount)
}

export function awardMessage(event: Award) {
  const verb = msg(event.kind === 'score' ? 'Scored' : event.kind === 'steal' ? 'Stolen' : 'Added')
  return event.points === undefined ? verb : joinMessages([verb, agendaPointMessage(event.points)])
}
