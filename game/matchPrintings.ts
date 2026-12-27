import fields from './data/printDisclosures.json' with { type: 'json' }
import { isPrinting, type Printings } from './poolPrintings.ts'
import type { View } from './types.ts'

// Only follow named paths in an already projected view. Each list expands
// one level, and only a full card face authorizes a walk through its hosts.
const paths = (names: string[]) => names.map(name => name.split('.'))
const faces = paths(fields.faces)
const ids = paths(fields.ids)
const deckOrders = paths(fields.deckOrders)
const events = new Map(Object.entries(fields.events).map(([kind, names]) => [kind, paths(names)]))

function visit(value: unknown, path: string[], emit: (v: unknown) => void, at = 0) {
  if (at === path.length) return emit(value)
  if (!value || typeof value !== 'object' || !Object.hasOwn(value, path[at])) return
  const child = (value as Record<string, unknown>)[path[at]]
  if (Array.isArray(child)) {
    for (const item of child) visit(item, path, emit, at + 1)
  } else visit(child, path, emit, at + 1)
}

export function disclosedCards(view: Partial<View>, add: (id: string) => void) {
  function id(value: unknown) {
    if (typeof value === 'string') add(value)
  }
  function face(value: unknown) {
    if (!value || typeof value !== 'object') return
    if ('id' in value) id(value.id)
    if ('seenId' in value) id(value.seenId)
    if ('hosted' in value && Array.isArray(value.hosted)) value.hosted.forEach(face)
  }
  for (const path of faces) visit(view, path, face)
  for (const path of ids) visit(view, path, id)
  for (const event of view.events ?? []) {
    for (const path of events.get(event.kind) ?? []) visit(event, path, id)
  }
}

// Call only on the final perspective, never on the engine or the raw frame.
// A full-information replay also authorizes deck order. A live snapshot's
// separate decklist grants never carry over to replay files or naming.
export function visiblePrintings(all: Printings | undefined, view: Partial<View>): Printings | undefined {
  if (!all) return
  const pins: Printings = {}
  if (!Object.keys(all).length) return pins
  const add = (id: unknown) => {
    if (typeof id === 'string' && !pins[id] && all[id] && isPrinting(id, all[id])) pins[id] = all[id]
  }
  disclosedCards(view, add)
  for (const path of deckOrders) visit(view, path, add)
  return pins
}
