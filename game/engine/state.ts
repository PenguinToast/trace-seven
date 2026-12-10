import type { Side } from '../types.ts'
import type { Piece, Run } from './api.ts'

export const sides: Side[] = ['corp', 'runner']
export const other = (s: Side): Side => (s === 'corp' ? 'runner' : 'corp')
export const bag = () => Object.create(null) as Record<string, number>
export const centralIds: readonly string[] = ['hq', 'rd', 'archives']
export const serverZones = ['ice', 'root'] as const
export function serverLabel(id: string) {
  if (id === 'hq') return 'HQ'
  if (id === 'rd') return 'R&D'
  if (id === 'archives') return 'Archives'
  if (id === 'new') return 'New remote'
  if (/^remote[1-9]\d*$/.test(id)) return 'Server ' + id.slice(6)
  throw Error('Unknown server ' + id)
}
export const central = (id?: string) => !!id && centralIds.includes(id)
// Snapshot whether the target's own text applied when the event occurred.
// It may be blanked or in a different zone by the end of a batch.
export type Occurrence = { event: string; target?: Piece; intrinsic?: true }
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
