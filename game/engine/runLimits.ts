import type { AbilityLimit, Game, Piece } from './api.ts'

export const usedThisRun = (g: Game, p: Piece) => !!g.run?.flags[p.uid]
export const isRunSource = (g: Game, p: Piece) => g.run?.source === p
export const encountersThisRun = (g: Game) => g.run?.flags.encounters ?? 0

export function runLimit(label: string, spent: AbilityLimit['spent'] = usedThisRun, applies?: AbilityLimit['applies']): AbilityLimit {
  return { label, spent, applies }
}
