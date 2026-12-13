import type { Face, View } from '../types.ts'
import { hostRule } from './hosting.ts'
import type { Puzzle, PuzzleSelection, PuzzleZone, Slot } from './types.ts'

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

// Keep each host's pile separate so slot numbers stay relative to that
// host. No matching host differs from a host with no cards on it.
export function selectionPiles(p: Puzzle, selection: PuzzleSelection): Slot[][]
export function selectionPiles(p: View, selection: PuzzleSelection): (Face | string)[][]
export function selectionPiles(p: Puzzle | View, { zone, server, hosts = [], counter }: PuzzleSelection) {
  const top = puzzleZone(p, zone, server)
  let piles = top ? [top] : []
  for (const [depth, host] of hosts.entries()) {
    const installed = !!counter || depth + 1 < hosts.length
    const next: (Slot | Face)[][] = []
    for (const pile of piles) {
      const candidates = host.position === undefined ? pile : pile.slice(host.position - 1, host.position)
      for (const candidate of candidates) {
        const node = typeof candidate === 'string' ? { id: candidate } : candidate
        if (host.id && node.id !== host.id) continue
        // Live and restored boards record whether children are installed.
        // For setup and empty hosts, the card's hosting rule determines this.
        if ('uid' in node && node.hosted?.length) {
          if (installed && !node.hosted.some(child => child.hostedState === 'installed')) continue
        } else {
          if (!node.id) continue
          const rule = hostRule({ id: node.id, rezzed: node.rezzed ?? !('actions' in p) })
          if (!rule || (installed && !rule.installed)) continue
        }
        next.push(node.hosted ?? [])
      }
    }
    piles = next
  }
  return piles
}

export function zoneRange<T>(pile: T[], { start = 1, count = pile.length }: Pick<PuzzleSelection, 'start' | 'count'>) {
  return pile.slice(start - 1, start - 1 + count)
}
