import type { View } from '../types.ts'
import type { PuzzleCondition } from './types.ts'
import { counterOn } from '../cardCounters.ts'
import { selectionPiles, zoneRange } from './zones.ts'

// Only puzzle plan selection can consult the full projection. A condition
// returns a boolean. No cards or handles are passed on to the pilot.
export function matchesBoard(board: View, rule: PuzzleCondition): boolean {
  if ('all' in rule) return rule.all.every(child => matchesBoard(board, child))
  if ('any' in rule) return rule.any.some(child => matchesBoard(board, child))
  const value = conditionValue(board, rule)
  if (value === undefined) return false
  if ('equals' in rule) return value === rule.equals
  if ('atLeast' in rule) return value >= rule.atLeast
  return value <= rule.atMost
}

export function conditionValue(board: View, rule: Exclude<PuzzleCondition, { all: unknown } | { any: unknown }>) {
  if ('resource' in rule) return board[rule.side][rule.resource] ?? 0
  const piles = selectionPiles(board, rule)
  if (!piles.length) return
  let value = 0
  for (const pile of piles) for (const card of zoneRange(pile, rule)) {
    if (rule.card && (typeof card === 'string' ? card : card.id) !== rule.card) continue
    value += rule.counter ? counterOn(card, rule.counter) : 1
  }
  return value
}
