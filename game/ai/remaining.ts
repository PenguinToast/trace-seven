import type { View } from '../types.ts'
import { cardHints } from '../registry.ts'
import { spec } from './shared.ts'

// Share only the printed relationship. A reverse still fights, scores
// and pays costs as the visible design. A patch is its own deck print.
export function deckPrint(id: string) {
  const h = cardHints[id]
  return h?.outsideDeck ? undefined : h?.front ?? id
}

// Only count our own cards. Incomplete lists or scripted extra cards can
// make the remaining composition unknowable even from the acting seat.
export function remainingDeck(v: View & { startingCards?: string[] }) {
  if (!v.decklist) return
  const pool = { ...v.decklist }, us = v[v.side]
  for (const title of v.startingCards ?? []) {
    const id = deckPrint(title)
    if (id) pool[id] = (pool[id] ?? 0) + 1
  }
  const outside = [...us.hand, ...us.discard, ...us.other, ...v.corp.scored, ...v.runner.scored, ...v.rig,
    ...v.servers.flatMap(s => [...s.root, ...s.ice])]
  for (const f of outside) {
    if (f.hosted) outside.push(...f.hosted)
    if (f.id && spec(f)?.side === v.side) {
      const id = deckPrint(f.id)
      if (!id) continue
      if (!pool[id]) return
      pool[id]--
    }
  }
  if (Object.values(pool).reduce((n, count) => n + count, 0) === us.deck) return pool
}
