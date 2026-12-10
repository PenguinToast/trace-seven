import { cards } from '../catalog.ts'
import { centralIds } from '../engine/state.ts'
import type { Side } from '../types.ts'
import type { Puzzle, PuzzleCounter, PuzzleResource, PuzzleZone, Slot } from './types.ts'
import { counterOn, puzzleZone, zoneRange } from './zones.ts'

export const markedServers = (p: Puzzle) => centralIds.filter(id => p.flags?.['mark:' + id])

export type ZoneRange = { zone: PuzzleZone; server?: string; start: number; count: number; whole: boolean }
export type IntelFact =
  | { kind: 'note'; text: string }
  | { kind: 'mark'; server: string }
  | { kind: 'resource'; side: Side; resource: Exclude<PuzzleResource, 'mark'>; value: number }
  | (ZoneRange & (
    | { kind: 'counter'; id: string; counter: PuzzleCounter; value: number }
    | { kind: 'cards'; ids: string[]; ordered: boolean; unrezzed?: boolean[] }
    | { kind: 'types'; types: string[] }
    | { kind: 'count' }
  ))

const idOf = (s: Slot) => typeof s === 'string' ? s : s.id

// Use the original setup, even after a draw or rewind. A partial selection
// must never disclose cards outside the range, nor a hidden deck order.
export function puzzleIntelFacts(p: Puzzle): IntelFact[] {
  return (p.intel ?? []).map((entry): IntelFact => {
    if (typeof entry === 'string') return { kind: 'note', text: entry }
    if ('resource' in entry) {
      const { side, resource } = entry
      if (resource === 'mark') return { kind: 'mark', server: markedServers(p)[0] }
      const value = resource === 'clicks' ? p.clicks : p[side][resource] ?? 0
      return { kind: 'resource', side, resource, value }
    }
    const { zone, server, start = 1, counter, show = 'cards' } = entry
    const pile = puzzleZone(p, zone, server)
    const count = counter ? 1 : entry.count ?? pile.length - start + 1
    const range = { zone, server, start, count, whole: start === 1 && count === pile.length }
    if (counter) {
      const slot = pile[start - 1]
      return { ...range, kind: 'counter', id: idOf(slot), counter, value: counterOn(slot, counter) }
    }
    if (show === 'count' || !count) return { ...range, kind: 'count' }
    const slots = zoneRange(pile, range)
    const ids = slots.map(idOf)
    if (show === 'types') return { ...range, kind: 'types', types: ids.map(id => cards[id].type).sort() }
    const ordered = show === 'cards' && (zone === 'rd' || zone === 'stack' || zone === 'ice')
    const unrezzed = ordered && zone === 'ice'
      ? slots.map(s => typeof s !== 'string' && s.rezzed === false) : undefined
    return { ...range, kind: 'cards', ids: ordered ? ids : ids.sort(), ordered, unrezzed }
  })
}
