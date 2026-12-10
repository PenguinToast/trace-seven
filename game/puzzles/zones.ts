import type { Face, View } from '../types.ts'
import type { Puzzle, PuzzleCounter, PuzzleSelection, PuzzleZone, Slot } from './types.ts'

// Setup and live projections use the same piles and slot order. Only
// the full projection carries deckOrder. An absent live server is
// different from an existing server with no ice.
export function puzzleZone(p: Puzzle, zone: PuzzleZone, server?: string): Slot[]
export function puzzleZone(p: View, zone: PuzzleZone, server?: string): (Face | string)[] | undefined
export function puzzleZone(p: Puzzle | View, zone: PuzzleZone, server?: string): (Slot | Face)[] | undefined {
  switch (zone) {
    case 'hq': return p.corp.hand ?? []
    case 'rd': return 'actions' in p ? p.corp.deckOrder : p.corp.deck ?? []
    case 'archives': return p.corp.discard ?? []
    case 'grip': return p.runner.hand ?? []
    case 'stack': return 'actions' in p ? p.runner.deckOrder : p.runner.deck ?? []
    case 'heap': return p.runner.discard ?? []
    case 'corpScored': return p.corp.scored ?? []
    case 'runnerScored': return p.runner.scored ?? []
    case 'rig': return p.rig ?? []
    case 'root':
    case 'ice': return p.servers?.find(s => s.id === server)?.[zone] ?? ('actions' in p ? undefined : [])
  }
}

export function zoneRange<T>(pile: T[], { start = 1, count = pile.length }: Pick<PuzzleSelection, 'start' | 'count'>) {
  return pile.slice(start - 1, start - 1 + count)
}

export function counterOn(card: Slot | Face, counter: PuzzleCounter) {
  return typeof card === 'string' ? 0 : card.counters?.[counter] ?? 0
}
