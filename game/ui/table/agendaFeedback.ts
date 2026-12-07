import { joinMessages, msg } from '../../engine/messages.ts'
import type { BoardEvent } from '../../types.ts'

export type Award = Extract<BoardEvent, { kind: 'score' | 'steal' | 'addToScore' }>
export const isAward = (event: BoardEvent): event is Award =>
  event.kind === 'score' || event.kind === 'steal' || event.kind === 'addToScore'

export function agendaPointMessage(n: number) {
  const amount = (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n)
  return msg(Math.abs(n) === 1 ? '{0} point' : '{0} points', amount)
}

export function awardMessage(event: Award) {
  const verb = msg(event.kind === 'score' ? 'Scored' : event.kind === 'steal' ? 'Stolen' : 'Added')
  return event.points === undefined ? verb : joinMessages([verb, agendaPointMessage(event.points)])
}
