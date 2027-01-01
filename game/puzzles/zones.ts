import type { Face, View } from '../types.ts'
import { hostRule } from './hosting.ts'
import { hostedCards, idOf, type Puzzle, type PuzzleSelection, type PuzzleZone, type Slot } from './types.ts'

// Setup and live projections use the same piles and slot order. Only
// the full projection carries deckOrder. An absent live server is
// different from an existing server with no ice.
export function puzzleZone(p: Puzzle, zone: PuzzleZone, server?: string): Slot[]
export function puzzleZone(p: View, zone: PuzzleZone, server?: string): (Face | string)[] | undefined
export function puzzleZone(p: Puzzle | View, zone: PuzzleZone, server?: string): (Slot | Face)[] | undefined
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
    case 'corpRemoved':
    case 'runnerRemoved': {
      const side = zone === 'corpRemoved' ? 'corp' : 'runner'
      return 'actions' in p ? p[side].other.filter(f => f.otherZone === 'removed') : p[side].other ?? []
    }
    case 'rig': return p.rig ?? []
    case 'root':
    case 'ice': return p.servers?.find(s => s.id === server)?.[zone] ?? ('actions' in p ? undefined : [])
  }
}

// An opening clue names one exact setup pile. Reply conditions can name
// several piles and are evaluated only by the native author replay.
export function setupPile(p: Puzzle, { zone, server, hosts = [], counter }: PuzzleSelection) {
  let pile = puzzleZone(p, zone, server)
  for (const [depth, host] of hosts.entries()) {
    if (!host.position) return
    const slot = pile[host.position - 1]
    if (!slot || host.id && idOf(slot) !== host.id) return
    const rule = hostRule(slot)
    if (!rule || !rule.installed && (counter || depth + 1 < hosts.length)) return
    pile = hostedCards(slot)
  }
  return pile
}

export function zoneRange<T>(pile: T[], { start = 1, count = pile.length }: Pick<PuzzleSelection, 'start' | 'count'>) {
  return pile.slice(start - 1, start - 1 + count)
}
