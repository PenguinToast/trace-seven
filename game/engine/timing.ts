import type { Side, View } from '../types.ts'

// Saved games and puzzle recordings share one version of the decision sequence.
export const currentTimingVersion = 8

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
// Only the first applicable event may supply a question for this window.
export const nextEvents = {
  initiation: ['approachIce'],
  inward: ['approachIce'],
  'approach-server': ['beforeApproach', 'approachServer'],
  'start-window': ['turnStart'],
  'end-window': ['turnEnd'],
  response: ['actionEnd'],
} as const satisfies Partial<Record<Stop, readonly string[]>>

export type ChoiceWindow = keyof typeof nextEvents
export type NextEvent = (typeof nextEvents)[ChoiceWindow][number]
export const precedesIce = (window?: Stop) => window === 'initiation' || window === 'inward'
export const priorityPhase = (window: Stop) => window === 'inward' ? 'movement' : window
export const timingPolicies = { smart: 'Smart', able: 'If able', always: 'Always', pass: 'Pass' } as const
export type Policy = keyof typeof timingPolicies
// Installation is a decision within an action, never a priority window.
export const timingChoices = { ...stops, 'program-install': 'Choose programs to trash' }
export type TimingChoice = keyof typeof timingChoices
export type Policies = Partial<Record<TimingChoice, Policy>>
export type InitialTiming = Partial<Record<Side, Pick<View, 'manualWindows' | 'stops'>>>
const programPolicies = { smart: timingPolicies.smart, always: timingPolicies.always }
export function timingModes(choice: TimingChoice) {
  return choice === 'program-install' ? programPolicies : timingPolicies
}
export function alwaysReviewPrograms({ manualWindows, stops }: Pick<View, 'manualWindows' | 'stops'>) {
  return manualWindows || stops?.['program-install'] === 'always'
}
export function canPrepare({ prepare, manualWindows, holding, stops }: Pick<View, 'prepare' | 'manualWindows' | 'holding' | 'stops'>) {
  return !!prepare && !manualWindows && !holding && (stops?.[prepare.window] ?? 'smart') === 'smart' &&
    (prepare.when !== 'continue' || prepare.window !== 'approach-ice' || (stops?.inward ?? 'smart') === 'smart')
}
// Only solution recordings expose these preferences. A pause records the
// resulting state, while an ordinary game keeps it private to the seat.
export const pauseSettings = {
  next: { key: 'hold', field: 'holding', label: 'Pause next' },
  all: { key: 'windows', field: 'manualWindows', label: 'Stop at all windows' },
  program: { key: 'review-programs', field: 'reviewPrograms', label: 'Review next program install' },
  funding: { key: 'funding', field: 'manualFunding', label: 'Choose credit sources manually' },
} as const
export const pauses = Object.keys(pauseSettings) as (keyof typeof pauseSettings)[]
const byKey = new Map<string, keyof typeof pauseSettings>(pauses.map(when => [pauseSettings[when].key, when]))
export function pauseForKey(key: string) {
  return byKey.get(key)
}

export function isPreferenceKey(key: string, side?: Side): boolean {
  return !!pauseForKey(key) || !!parseStop(key, side)
}

export function parseStop(key: string, side?: Side) {
  const [prefix, name, mode] = key.split('/')
  if (
    prefix === 'stop' &&
    Object.hasOwn(timingChoices, name) &&
    (name !== 'program-install' || side !== 'corp') &&
    Object.hasOwn(timingModes(name as TimingChoice), mode) &&
    key === [prefix, name, mode].join('/')
  )
    return { name: name as TimingChoice, mode: mode as Policy }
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
