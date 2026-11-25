import type { Deck } from './catalog.ts'
import { decks, fixedList, validate } from './catalog.ts'
import challengers from './data/challengers.json' with { type: 'json' }
import worlds from './data/worlds.json' with { type: 'json' }
import archetypes from './data/archetypes.json' with { type: 'json' }
export const library: Record<string, Deck> = Object.assign(
  Object.create(null),
  decks,
  challengers,
  archetypes,
  worlds,
)
export const bots = library

// Constructed lists can cross formats in Skirmish. The introductory
// decks have their own scoring or deckbuilding rules and must be paired.
export function canPair(player: Deck, enemy: Deck) {
  return (
    player.side !== enemy.side &&
    (fixedList(player.format) ? player.format === enemy.format : !fixedList(enemy.format))
  )
}
export function skirmishOpponents(all: Record<string, Deck>, player: Deck) {
  return Object.fromEntries(
    Object.entries(all).filter(
      ([key, enemy]) => canPair(player, enemy) && (enemy === library[key] || validate(enemy).length === 0),
    ),
  )
}
