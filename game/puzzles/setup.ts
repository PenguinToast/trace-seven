import type { Deck } from '../catalog.ts'
import type { Side } from '../types.ts'
import type { Puzzle, Slot } from './types.ts'

// Cards that remain in the position. These are trusted scenario inventories,
// never submitted, validated or offered as constructed decklists.
export function puzzleDecks(p: Puzzle): Record<Side, Deck> {
  const inventory = (side: Side, extras: Slot[]): Deck => {
    const seat = p[side]
    const cards: Record<string, number> = {}
    for (const slot of [...(seat.hand ?? []), ...(seat.deck ?? []), ...(seat.discard ?? []), ...extras]) {
      const id = typeof slot === 'string' ? slot : slot.id
      cards[id] = (cards[id] ?? 0) + 1
    }
    return { side, identity: seat.identity, name: p.title, format: 'puzzle', cards }
  }
  return {
    corp: inventory('corp', [
      ...(p.corp.scored ?? []),
      ...(p.runner.scored ?? []),
      ...(p.servers ?? []).flatMap((s) => [...(s.root ?? []), ...(s.ice ?? [])]),
    ]),
    runner: inventory('runner', p.rig ?? []),
  }
}

export const puzzleSeed = (p: Puzzle) => 'puzzle/' + p.id
