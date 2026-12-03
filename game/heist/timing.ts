import type { Job } from './model.ts'

// The public clock is either printed on a job or starts on commitment.
// Old games retain the original turn numbers, including edition 9's finale.
type Clock = { job: Job; edition?: number; pushDeadline?: number }

export const prepTurns = 4
export const finaleTurns = 9
export const raidCorpGoal = 4

// Only these jobs prescribe an order. Other jobs can offer several
// simultaneous targets or require a visit on a different turn.
export type BreachStop = 'hq' | 'rd' | 'archives' | 'remote'
export const breachRoutes: Partial<Record<Job, readonly BreachStop[]>> = {
  warehouse: ['archives', 'hq'],
  skyhook: ['rd', 'hq', 'rd'],
  sluice: ['remote', 'archives'],
}
export const raidGoal = (job: Job) => breachRoutes[job]?.length ?? (job === 'exchange' ? 6 : job === 'switchyard' ? 3 : 2)
export const timedFinale = (h: Clock) => h.job === 'hq' && h.edition === 9
export const agendaRace = (h: Clock) => (h.edition ?? 0) >= 10 && h.job !== 'relay'
export const raceRaid = (h: Clock) => agendaRace(h) && h.job !== 'hq'

export function deadline(h: Clock): number | undefined {
  if (h.job === 'hq') return timedFinale(h) ? finaleTurns : undefined
  if (h.job === 'relay') return (h.edition ?? 0) >= 13 ? 3 : 2
  if (raceRaid(h)) return h.pushDeadline
  return h.job === 'evidence' ? 3 : prepTurns
}

// Once committed, the Runner has any clicks still available and one
// complete Runner turn. Relay and legacy jobs never extend their clock.
export function pushBy(h: Clock, turn: number) {
  return deadline(h) ?? turn + 1
}
