import type { Side } from '../types.ts'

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
