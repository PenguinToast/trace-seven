import { fixedList, formatId, formatSpec } from './catalog.ts'
import { historyPools, type HistoryFamily } from './formatHistory.ts'

// A preference for a future setup. Decks, rooms and matches always store
// the resolved edition, even when created from a moving preference.
export type RuleChoice = { current: HistoryFamily } | { exact: string }
export const defaultChoice: RuleChoice = { current: 'standard' }
export const tournamentFamilies = ['standard', 'startup', 'eternal', 'reboot'] as const satisfies readonly HistoryFamily[]

export function latest(family: HistoryFamily) {
  const pool = historyPools.find(pool => pool.family === family)!
  return formatId(pool, pool.list)
}

export function chosenFormat(choice: RuleChoice) {
  return 'exact' in choice ? choice.exact : latest(choice.current)
}

export function validChoice(value: unknown, context: 'deck' | 'room' | 'skirmish'): value is RuleChoice {
  if (!value || typeof value !== 'object' || Object.keys(value).length !== 1) return false
  if ('current' in value) return tournamentFamilies.some(family => value.current === family)
  return 'exact' in value && typeof value.exact === 'string' &&
    (!!formatSpec(value.exact) || context !== 'deck' && fixedList(value.exact))
}

export function roomChoice(defaults?: { format: string; ruleChoice?: RuleChoice } | null): RuleChoice {
  if (validChoice(defaults?.ruleChoice, 'room')) return defaults.ruleChoice
  // Older clients only saved an edition. Preserve it even if it happens
  // to match today's regular list. Retired boxes stay in existing rooms.
  const saved = { exact: defaults?.format }
  return validChoice(saved, 'room') ? saved : defaultChoice
}
