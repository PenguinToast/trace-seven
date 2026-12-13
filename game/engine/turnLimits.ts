import type { AbilityLimit, Game, Piece } from './api.ts'

export const usedThisTurn = (g: Game, p: Piece) => p.marks.used === g.serial
export const once = (g: Game, p: Piece) => !usedThisTurn(g, p)

export function turnLimit(label: string, spent: AbilityLimit['spent'] | string = 'used', applies?: AbilityLimit['applies']): AbilityLimit {
  if (typeof spent !== 'string') return { label, spent, applies }
  return { label, stamp: spent, spent: (g, p) => p.marks[spent] === g.serial, applies }
}
