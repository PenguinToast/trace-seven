import type { View } from '../types.ts'

// CR 5.6, 5.7 and 6.9. The two movement windows have different rez permissions.
export const stops = {
  'start-window': 'Before turn begins',
  response: 'Before and after actions',
  'end-window': 'After discarding',
  initiation: 'Run begins',
  'approach-ice': 'Approach ice',
  'encounter-ice': 'Encounter ice',
  movement: 'Before jack out',
  inward: 'Between pieces of ice',
  'approach-server': 'Before approaching server',
}
export type Stop = keyof typeof stops
export const precedesIce = (window?: Stop) => window === 'initiation' || window === 'inward'
export const priorityPhase = (window: Stop) => window === 'inward' ? 'movement' : window
export const timingPolicies = { smart: 'Smart', able: 'If able', always: 'Always', pass: 'Pass' } as const
export type Policy = keyof typeof timingPolicies
export type Policies = Partial<Record<Stop, Policy>>
export function canPrepare({ prepare, manualWindows, holding, stops }: Pick<View, 'prepare' | 'manualWindows' | 'holding' | 'stops'>) {
  return !!prepare && !manualWindows && !holding && (stops?.[prepare.window] ?? 'smart') === 'smart' &&
    (prepare.when !== 'continue' || prepare.window !== 'approach-ice' || (stops?.inward ?? 'smart') === 'smart')
}
export function parseStop(key: string) {
  const [prefix, name, mode] = key.split('/')
  if (
    prefix === 'stop' &&
    Object.hasOwn(stops, name) &&
    Object.hasOwn(timingPolicies, mode) &&
    key === [prefix, name, mode].join('/')
  )
    return { name: name as Stop, mode: mode as Policy }
}
export function step(stop: Stop, active: string) {
  const corp = active === 'corp'
  return {
    'start-window': corp ? '5.6.1b' : '5.7.1b',
    response: corp ? '5.6.2a' : '5.7.1e',
    'end-window': corp ? '5.6.3b' : '5.7.2b',
    initiation: '6.9.1e',
    'approach-ice': '6.9.2b',
    'encounter-ice': '6.9.3b',
    movement: '6.9.4b',
    inward: '6.9.4e',
    'approach-server': '6.9.4e',
  }[stop]
}
