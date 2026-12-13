import { cards } from '../catalog.ts'
import { central, centralIds } from '../engine/state.ts'
import type { Side } from '../types.ts'
import { idOf, openingClicks, type Puzzle, type PuzzleCounter, type PuzzleResource, type PuzzleSelection, type PuzzleZone } from './types.ts'
import type { CardPosition } from './locations.ts'
import { counterOn } from '../cardCounters.ts'
import { selectionPiles, zoneRange } from './zones.ts'

export const markedServers = (p: Puzzle) => centralIds.filter(id => p.flags?.['mark:' + id])

export type ZoneRange = {
  zone: PuzzleZone
  server?: string
  hosts?: CardPosition[]
  start: number
  count: number
  whole: boolean
}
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

// Changing the starting board can make a saved clue stale. Both preview
// and publication check the exact same host path and range.
export function intelSelection(p: Puzzle, entry: PuzzleSelection) {
  const { server, hosts, start = 1, counter } = entry
  if (server && !central(server) && !p.servers?.some(s => s.id === server)) return
  if (hosts?.some(h => !h.position)) return
  const [pile] = selectionPiles(p, entry)
  if (!pile) return
  const count = counter ? 1 : entry.count ?? pile.length - start + 1
  if (start > Math.max(1, pile.length) || start - 1 + count > pile.length) return
  return { pile, start, count }
}

// Use the original setup, even after a draw or rewind. A partial selection
// must never disclose cards outside the range, nor a hidden deck order.
export function puzzleIntelFacts(p: Puzzle): IntelFact[] {
  return (p.intel ?? []).map((entry): IntelFact => {
    if (typeof entry === 'string') return { kind: 'note', text: entry }
    if ('resource' in entry) {
      const { side, resource } = entry
      if (resource === 'mark') return { kind: 'mark', server: markedServers(p)[0] }
      const value = resource === 'clicks' ? openingClicks(p, side) : p[side][resource] ?? 0
      return { kind: 'resource', side, resource, value }
    }
    const { zone, server, counter, show = 'cards' } = entry
    const selection = intelSelection(p, entry)
    if (!selection) throw Error('This fact no longer matches the position. Edit or remove it.')
    const { pile, start, count } = selection
    // Include a host name only if the author explicitly disclosed it.
    const hosts = entry.hosts?.map(({ position, id }) => ({ position, ...(id && { id }) }))
    const range = { zone, server, ...(hosts && { hosts }), start, count, whole: start === 1 && count === pile.length }
    if (counter) {
      const slot = pile[start - 1]
      return { ...range, kind: 'counter', id: idOf(slot), counter, value: counterOn(slot, counter) }
    }
    if (show === 'count' || !count) return { ...range, kind: 'count' }
    const slots = zoneRange(pile, range)
    const ids = slots.map(idOf)
    if (show === 'types') return { ...range, kind: 'types', types: ids.map(id => cards[id].type).sort() }
    const ordered = show === 'cards' && (!!hosts || zone === 'rd' || zone === 'stack' || zone === 'ice')
    const unrezzed = ordered && !hosts && zone === 'ice'
      ? slots.map(s => typeof s !== 'string' && s.rezzed === false) : undefined
    return { ...range, kind: 'cards', ids: ordered ? ids : ids.sort(), ordered, unrezzed }
  })
}
