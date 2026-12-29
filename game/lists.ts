import type { Deck } from './catalog.ts'
import { decks, fixedList, validate } from './catalog.ts'
import challengers from './data/challengers.json' with { type: 'json' }
import originals from './data/originalDecks.json' with { type: 'json' }
import worlds from './data/worlds.json' with { type: 'json' }
import archetypes from './data/archetypes.json' with { type: 'json' }
import sparringCorp from './data/sparringCorp.json' with { type: 'json' }
import sparringRunner from './data/sparringRunner.json' with { type: 'json' }
import advancedSparring from './data/advancedSparring.json' with { type: 'json' }
import startupSparring from './data/startupSparring.json' with { type: 'json' }
import eternalSparring from './data/eternalSparring.json' with { type: 'json' }
import rebootLists from './data/rebootPreconstructed.json' with { type: 'json' }
import historicalStandard from './data/historicalStandard.json' with { type: 'json' }

type Guides = Record<string, Deck & { opening: string; watch: string; counter: string }>
export const sparringSets: { faction: Guides; advanced: Guides; startup: Guides; eternal: Record<string, Deck> } = {
  faction: Object.assign(Object.create(null), sparringCorp, sparringRunner),
  advanced: Object.assign(Object.create(null), advancedSparring),
  startup: Object.assign(Object.create(null), startupSparring),
  eternal: Object.assign(Object.create(null), eternalSparring),
}
export const sparring: Guides = Object.assign(Object.create(null), sparringSets.faction, sparringSets.advanced, sparringSets.startup)

export type SparringSet = keyof typeof sparringSets
export function sparringSet(id: string): SparringSet | undefined {
  return (Object.keys(sparringSets) as SparringSet[]).find(set => sparringSets[set][id])
}

// Keep the original twelve pairings as the default for historical benchmarks.
export function sparringPool(set = 'faction') {
  if (Object.hasOwn(sparringSets, set)) return sparringSets[set as SparringSet]
  throw Error('Set SPARRING_SET to faction, advanced, startup or eternal.')
}
// Coaching belongs to the preset. Saved copies and room submissions are ordinary decks.
const sparringDecks = Object.fromEntries(
  Object.entries(sparring).map(([key, { opening, watch, counter, ...deck }]) => [key, deck]),
)
// A complexity rating belongs to the published list, not to an edited
// copy, submitted deck or match. Preserve the order of the community list.
export const rebootRatings: Record<string, number> = Object.create(null)
const rebootPreconstructed = Object.fromEntries(
  Object.entries(rebootLists).map(([key, { complexity, ...deck }]) => {
    rebootRatings[key] = complexity
    return [key, deck]
  }),
)
// Keep the publication IDs and matchup recommendations outside submitted decks.
export const historicalDecks: Record<string, Deck> = Object.create(null)
export const historicalMatchups = Object.entries(historicalStandard).map(([format, { pools, corp, runner }]) => {
  function add(side: Deck['side'], { nrdb, name, identity, cards }: typeof corp | typeof runner) {
    const key = 'nrdb' + nrdb
    historicalDecks[key] = { name, side, format, identity, cards }
    return key
  }
  return { pools, corp: add('corp', corp), runner: add('runner', runner) }
})
export const library: Record<string, Deck> = Object.assign(
  Object.create(null),
  decks,
  sparringDecks,
  challengers,
  archetypes,
  worlds,
  originals,
  historicalDecks,
  sparringSets.eternal,
  rebootPreconstructed,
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
