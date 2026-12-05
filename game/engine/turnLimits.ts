import type { Game, Piece } from './api.ts'
import type { Face } from '../types.ts'
import type { Viewer } from './projection.ts'

// Read the same stamp or occurrence count as the rule. In particular,
// declining a first-time trigger can close the opportunity without a play.
type Status = boolean | number | undefined
type Test = (g: Game, p: Piece) => Status
type Applies = (g: Game, p: Piece, viewer: Viewer) => Status
export type TurnLimit = { label: string; spent: Test; applies?: Applies }

export const usedThisTurn = (g: Game, p: Piece) => p.marks.used === g.serial
export const once = (g: Game, p: Piece) => !usedThisTurn(g, p)

export function turnLimit(label: string, spent: Test = usedThisTurn, applies?: Applies): TurnLimit {
  return { label, spent, applies }
}

export function describeLimits(g: Game, p: Piece, viewer: Viewer, limits: TurnLimit[]): Face['turnLimits'] {
  const result = []
  for (const { label, spent, applies } of limits) {
    if (!applies || applies(g, p, viewer)) result.push({ label, used: !!spent(g, p) })
  }
  return result.length ? result : undefined
}
