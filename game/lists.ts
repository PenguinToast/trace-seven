import type { Deck } from './catalog.ts'
import { decks, fixedList, validate } from './catalog.ts'
import challengers from './data/challengers.json' with { type: 'json' }
import originals from './data/originalDecks.json' with { type: 'json' }
import worlds from './data/worlds.json' with { type: 'json' }
import archetypes from './data/archetypes.json' with { type: 'json' }
import sparringCorp from './data/sparringCorp.json' with { type: 'json' }
import sparringRunner from './data/sparringRunner.json' with { type: 'json' }
import advancedSparring from './data/advancedSparring.json' with { type: 'json' }

type Guides = Record<string, Deck & { opening: string; watch: string; counter: string }>
export const sparringSets: Record<'faction' | 'advanced', Guides> = {
  faction: Object.assign(Object.create(null), sparringCorp, sparringRunner),
  advanced: Object.assign(Object.create(null), advancedSparring),
}
export const sparring: Guides = Object.assign(Object.create(null), ...Object.values(sparringSets))

// Keep the original twelve pairings as the default for historical benchmarks.
export function sparringPool(set = 'faction') {
  if (set === 'faction' || set === 'advanced') return sparringSets[set]
  throw Error('Set SPARRING_SET to faction or advanced.')
}
// Coaching belongs to the preset. Saved copies and room submissions are ordinary decks.
const sparringDecks = Object.fromEntries(
  Object.entries(sparring).map(([key, { opening, watch, counter, ...deck }]) => [key, deck]),
)
export const library: Record<string, Deck> = Object.assign(
  Object.create(null),
  decks,
  sparringDecks,
  challengers,
  archetypes,
  worlds,
  originals,
)
export const bots = library

export function constructedPairs(pool: Record<string, Deck>) {
  const ids = (side: Deck['side']) =>
    Object.keys(pool).filter((k) => pool[k].side === side && !fixedList(pool[k].format))
  const runners = ids('runner')
  return ids('corp').flatMap((c) => runners.map((r) => [c, r]))
}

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

// Recheck saved and preset lists against the same edition in rooms and
// Skirmish. Keep illegal lists available to inspect without changing originals.
export function editionDecks(all: Record<string, Deck>, side: Deck['side'], format?: string) {
  const lists: Record<string, Deck> = {}
  for (const [key, deck] of Object.entries(all)) {
    if (deck.side !== side || format && fixedList(deck.format) !== fixedList(format)) continue
    lists[key] = format && format !== deck.format ? { ...deck, format } : deck
  }
  return lists
}
