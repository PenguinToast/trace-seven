import type { Side } from '../types.ts'
import type { Game, ModifierObserver, Piece, PlayerState } from './api.ts'
import type { Match } from './match.ts'
import { sides } from './state.ts'
import type { Contribution, SampleStat } from './statChanges.ts'

export function winGoal(g: Game & { goal: number }, side: Side, contribute?: ModifierObserver) {
  return g.goal + g.mod('goal', g[side].identity, side, contribute) +
    g.mod('sharedGoal', g[side].identity, undefined, contribute)
}

export function pointValue(g: Game, p: Piece, contribute?: ModifierObserver) {
  const base = (p.card.points ?? 0) + (p.marks.bonusPoints || 0)
  if (base) contribute?.(p, base)
  return base + g.mod('points', p, undefined, contribute)
}

export function pointTotal(g: Game, player: PlayerState, contribute?: ModifierObserver) {
  return player.scored.reduce((n, p) => n + pointValue(g, p, contribute), player.extraPoints)
}

// Use the same calculations as the win checks and board. Keep the actual
// contributors, including penalties that can offset another card's bonus.
export function samplePlayerStats(g: Match, record: SampleStat) {
  let parts: Contribution[] = []
  const observe: ModifierObserver = (source, value) => parts.push({ source, value })
  for (const side of sides) {
    const player = g[side]
    if (player.core) parts.push({ source: 'core-damage', value: -player.core })
    record('handSize', side, g.handSize(side, observe), parts)
    parts = []
    record('goal', side, winGoal(g, side, observe), parts)
    parts = []
    record('points', side, pointTotal(g, player, observe), parts)
    parts = []
  }
  record('maxMemory', 'runner', g.maxMemory(observe), parts)
}
