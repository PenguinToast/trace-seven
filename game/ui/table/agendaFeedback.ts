import type { BoardEvent } from '../../types.ts'

export type Award = Extract<BoardEvent, { kind: 'score' | 'steal' | 'addToScore' }>
export const isAward = (event: BoardEvent): event is Award =>
  event.kind === 'score' || event.kind === 'steal' || event.kind === 'addToScore'
export const agendaPoints = (n: number) =>
  (n > 0 ? '+' : n < 0 ? '−' : '') + Math.abs(n) + (Math.abs(n) === 1 ? ' point' : ' points')

export function awardCaption(event: Award) {
  const verb = event.kind === 'score' ? 'Scored' : event.kind === 'steal' ? 'Stolen' : 'Added'
  return event.points === undefined ? verb : verb + ' · ' + agendaPoints(event.points)
}
