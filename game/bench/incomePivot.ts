// Experimental league control. Does an income engine need to keep expanding
// when the deck has no operation that converts protected remotes into counters?
import { choose, type Memory } from '../ai.ts'
import { corpStyle } from '../ai/decks.ts'
import { remote } from '../ai/shared.ts'
import { cardHints } from '../registry.ts'
import type { Deck } from '../catalog.ts'
import type { View } from '../types.ts'

export function incomePivot(v: View, memory: Memory, opponent: Deck) {
  if (v.side !== 'corp') throw Error('income-pivot is a Corp policy')
  const style = memory.corpStyle ??= corpStyle(v)
  const play = () => choose(v, 'hard', memory, opponent.cards)
  if (!style.horizontal || v.servers.filter(s => remote(s) && s.ice.length && s.root.length).length < 3)
    return play()
  const effects = Object.keys(v.decklist ?? {}).map(id => cardHints[id]?.protectedRemotePayoff)
  if (!effects.includes('economy') || effects.includes('advancement')) return play()
  // Keep the original deck classification. If the Runner dismantles a
  // remote, expansion becomes valuable again on the next decision.
  memory.corpStyle = { ...style, horizontal: false }
  try {
    return play()
  } finally {
    memory.corpStyle = style
  }
}
