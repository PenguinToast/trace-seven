import { deckIssues, fixedList, type Deck } from '../catalog.ts'
import { editionDecks, sparringSets } from '../lists.ts'
import { rival, sides } from '../protocol.ts'
import { chosenFormat, defaultChoice, validChoice, type RuleChoice } from '../ruleChoice.ts'
import type { Side } from '../types.ts'

type Lists = Record<string, Deck>

function playable(deck?: Deck) {
  return deck && !deckIssues(deck).length
}

export function practiceRules(all: Lists, initial: string, saved?: RuleChoice | null): RuleChoice | null {
  if (initial) {
    // Testing a saved list must never switch the player's deck or its rules.
    const deck = all[initial]
    const exact = { exact: deck?.format }
    if (!deck || !validChoice(exact, 'skirmish')) return null
    return Object.values(editionDecks(all, rival(deck.side), deck.format)).some(playable) ? exact : null
  }
  if (saved !== undefined) return saved
  const format = chosenFormat(defaultChoice)
  return sides.every(side => Object.values(editionDecks(all, side, format)).some(playable)) ? defaultChoice : null
}

type Pair = { side: Side; key: string; enemy: string }
export type PracticeWorkshop = Pair & { choice: RuleChoice; remember: boolean; seat: Side }

// Reconsider selected decks only when the player changes rules. Profile updates
// must make a deleted or edited deck visible, never silently choose another.
export function practicePair(all: Lists, pair: Pair, choice: RuleChoice | null): Pair {
  const format = choice ? chosenFormat(choice) : undefined
  // Fixed rules temporarily use both presets. Keep the constructed selections.
  if (format && fixedList(format)) return pair
  function pick(side: Side, id: string, opponent = false) {
    const decks = editionDecks(all, side, format)
    const legal = (key: string) => playable(decks[key]) && !(opponent && fixedList(decks[key].format))
    if (legal(id)) return id
    return Object.keys(decks).find(k => !fixedList(decks[k].format) && legal(k))
      ?? (decks[id] ? id : Object.keys(decks)[0] ?? id)
  }
  return { side: pair.side, key: pick(pair.side, pair.key), enemy: pick(rival(pair.side), pair.enemy, true) }
}

// Offer the faction shortcuts only for sets that work across all matchups.
// Individually legal decks from other sets remain accessible in the browser.
export function practiceSets(format?: string) {
  return (['faction', 'advanced'] as const).filter(set =>
    !format || Object.values(sparringSets[set]).every(deck => playable({ ...deck, format })))
}
