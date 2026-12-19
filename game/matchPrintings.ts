import { isPrinting, type Printings } from './poolPrintings.ts'
import type { Face, View } from './types.ts'

// Call only on the final perspective, never on the engine or the raw frame.
// A printing identifies a design in the registered deck. A name in a prompt,
// declaration, rule or chat message isn't evidence that a copy exists.
export function visiblePrintings(all: Printings | undefined, view: Partial<View>,
  ...lists: (Record<string, number> | undefined)[]): Printings | undefined {
  if (!all) return
  const pins: Printings = {}
  if (!Object.keys(all).length) return pins
  const add = (id?: string) => {
    if (id && !pins[id] && all[id] && isPrinting(id, all[id])) pins[id] = all[id]
  }
  function face(f: Face) {
    add(f.id)
    add(f.seenId)
    f.hosted?.forEach(face)
  }
  for (const player of [view.corp, view.runner]) if (player) {
    face(player.identity)
    player.hand.forEach(face)
    player.discard.forEach(face)
    player.scored.forEach(face)
    player.other.forEach(face)
    player.deckOrder?.forEach(add)
  }
  view.rig?.forEach(face)
  for (const site of view.servers ?? []) {
    site.ice.forEach(face)
    site.root.forEach(face)
  }
  if (view.focus) face(view.focus)
  add(view.accessing?.id)
  add(view.priorAccess?.id)
  add(view.runSource?.id)
  for (const e of view.events ?? []) {
    // Includes cards revealed or returned to hiding in the same decision.
    switch (e.kind) {
      case 'play': case 'resolve': case 'install': case 'trash': case 'return': case 'remove': case 'transfer':
      case 'score': case 'steal': case 'addToScore': case 'forfeit': case 'psi': case 'trace': case 'prevent':
        add(e.id)
        break
      case 'reveal': case 'look': case 'sabotage': case 'aside':
        e.ids?.forEach(add)
        break
      case 'damage':
        for (const lost of e.lost) add(lost.id)
        add(e.source)
        break
      case 'run':
        add(e.access?.id)
        add(e.start?.sourceId)
        add(e.replacedBy?.id)
        break
    }
    add(e.action?.id)
  }
  for (const list of [view.decklist, ...lists]) if (list) Object.keys(list).forEach(add)
  return pins
}
