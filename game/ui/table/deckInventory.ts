import type { Face, Side, View } from '../../types.ts'

// Derive copies from the same information the player sees. A search or
// access can display a card still in the deck, so never count focus, menu
// entries or log records as cards that left it.
export function remainingCards(view: View, side: Side, list?: Record<string, number>) {
  if (side !== view.side || !list) return
  const remaining = { ...list }
  const seen = new Set<string>()
  function subtract(face: Face) {
    if (seen.has(face.uid)) return
    seen.add(face.uid)
    if (face.id && Object.hasOwn(remaining, face.id)) remaining[face.id]--
    face.hosted?.forEach(subtract)
  }

  const player = view[side]
  for (const pile of [player.hand, player.discard, player.other, view.corp.scored, view.runner.scored, view.rig])
    pile.forEach(subtract)
  for (const server of view.servers) {
    server.ice.forEach(subtract)
    server.root.forEach(subtract)
  }
  // Withhold the breakdown if a temporary zone or older recording leaves
  // cards unaccounted for. Never consult the private ordered deck.
  let total = 0
  for (const [id, count] of Object.entries(remaining)) {
    if (count < 0) return
    if (!count) delete remaining[id]
    total += count
  }
  return total === player.deck ? remaining : undefined
}
