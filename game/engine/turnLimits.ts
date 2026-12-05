import type { AbilityLimit, Game, Piece } from './api.ts'

export const usedThisTurn = (g: Game, p: Piece) => p.marks.used === g.serial
export const once = (g: Game, p: Piece) => !usedThisTurn(g, p)

export function turnLimit(label: string, spent: AbilityLimit['spent'] = usedThisTurn, applies?: AbilityLimit['applies']): AbilityLimit {
  return { label, spent, applies }
}
