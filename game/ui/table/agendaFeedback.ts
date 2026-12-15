import { joinMessages, msg } from '../../engine/messages.ts'
import type { BoardEvent, Face } from '../../types.ts'

export type Award = Extract<BoardEvent, { kind: 'score' | 'steal' | 'addToScore' }>
export const isAward = (event: BoardEvent): event is Award =>
  event.kind === 'score' || event.kind === 'steal' || event.kind === 'addToScore'

// The Runner's focus identifies the copy *before* the steal. On the
// next access the same temporary handle can point at a different card.
export function stolenFromHQ(award: Award, hand: Face[], focus?: Face) {
  if (award.kind !== 'steal' || award.from !== 'hq') return
  const exact = hand.find(f => f.uid === award.uid && f.id === award.id)
  if (exact) return exact
  if (focus?.id === award.id && focus.uid.startsWith('seen-'))
    return hand.find(f => f.uid === focus.uid && f.id === award.id)
}

export function agendaPointMessage(n: number) {
  const amount = (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n)
  return msg(Math.abs(n) === 1 ? '{0} point' : '{0} points', amount)
}

export function awardMessage(event: Award) {
  const verb = msg(event.kind === 'score' ? 'Scored' : event.kind === 'steal' ? 'Stolen' : 'Added')
  return event.points === undefined ? verb : joinMessages([verb, agendaPointMessage(event.points)])
}
