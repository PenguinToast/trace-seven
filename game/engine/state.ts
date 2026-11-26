import type { Side } from '../types.ts'
import type { Effect, Piece, Run } from './api.ts'

export const sides: Side[] = ['corp', 'runner']
export const other = (s: Side): Side => (s === 'corp' ? 'runner' : 'corp')
export const bag = () => Object.create(null) as Record<string, number>
export const centralIds: readonly string[] = ['hq', 'rd', 'archives']
export const central = (id?: string) => !!id && centralIds.includes(id)
export type Occurrence = { event: string; target?: Piece; extra?: Effect }
export function remove<T>(list: T[], item: T) {
  const index = list.indexOf(item)
  if (index >= 0) list.splice(index, 1)
}

export function createRun(server: string, props: Partial<Run>): Run {
  return {
    server,
    phase: 'initiation',
    position: 0,
    subs: [],
    successful: false,
    ended: false,
    accessed: 0,
    stolen: 0,
    extra: 0,
    credits: 0,
    boosts: bag(),
    flags: bag(),
    ...props,
  }
}

// A forced encounter or standalone breach still needs position and access
// state. duringRun() excludes this context from run-only effects and costs.
export function offRun(server: string): Run {
  return createRun(server, { phase: 'breach', flags: { offRun: 1 } })
}
