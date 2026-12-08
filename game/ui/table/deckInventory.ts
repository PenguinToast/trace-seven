import type { Face, Side, View } from '../../types.ts'
import { extraPile } from './piles.ts'

export type Location =
  | { zone: 'installed'; server?: string; ice?: boolean }
  | { zone: 'hosted'; host: Face }
  | { zone: 'hand' | 'discard' | 'scored' | 'stolen' | ReturnType<typeof extraPile> }

// Count only physical cards in the current projection. The same card may
// also appear in focus, choices or the log, even while still in the deck.
function visitCards(view: View, side: Side, visit: (id: string, location: Location) => void) {
  const seen = new Set<string>()
  function add(face: Face, location: Location) {
    if (seen.has(face.uid)) return
    seen.add(face.uid)
    if (face.id) visit(face.id, location)
    face.hosted?.forEach(child => add(child, { zone: 'hosted', host: face }))
  }

  const player = view[side]
  player.hand.forEach(f => add(f, { zone: 'hand' }))
  player.discard.forEach(f => add(f, { zone: 'discard' }))
  player.other.forEach(f => add(f, { zone: extraPile(f) }))
  view.corp.scored.forEach(f => add(f, { zone: 'scored' }))
  view.runner.scored.forEach(f => add(f, { zone: 'stolen' }))
  view.rig.forEach(f => add(f, { zone: 'installed' }))
  for (const { label, ice, root } of view.servers) {
    ice.forEach(f => add(f, { zone: 'installed', server: label, ice: true }))
    root.forEach(f => add(f, { zone: 'installed', server: label }))
  }
}

// An unlocated copy could be in several hidden zones. Never assign it to
// the deck by subtraction or remember a location after it becomes private.
export function knownLocations(view: View, side: Side, list: Record<string, number>) {
  const found = new Map<string, Location[]>()
  visitCards(view, side, (id, location) => {
    if (!Object.hasOwn(list, id)) return
    const copies = found.get(id) ?? []
    if (copies.length < list[id]) copies.push(location)
    found.set(id, copies)
  })
  return found
}

export function remainingCards(view: View, side: Side, list?: Record<string, number>) {
  if (side !== view.side || !list) return
  const remaining = { ...list }
  visitCards(view, side, id => {
    if (Object.hasOwn(remaining, id)) remaining[id]--
  })
  // Withhold the breakdown if a temporary zone or older recording leaves
  // cards unaccounted for. Never consult the private ordered deck.
  let total = 0
  for (const [id, count] of Object.entries(remaining)) {
    if (count < 0) return
    if (!count) delete remaining[id]
    total += count
  }
  return total === view[side].deck ? remaining : undefined
}
