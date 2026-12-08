import { validate, type Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import standings from './worlds2026/cut.json' with { type: 'json' }
import swiss from './worlds2026/swiss.json' with { type: 'json' }

// Keep the 16 registrations, but deal each distinct list only once per
// pairing. Different publishers and printing IDs can describe the same deck.
export function worlds2026() {
  const decks: Record<string, Deck> = {}
  const heldOut = new Set<string>()
  const seen = new Map<string, string>()
  function add(key: string, deck: Deck) {
    const errors = validate(deck)
    if (errors.length) throw Error(key + ': ' + errors.join(', '))
    const signature = JSON.stringify([deck.identity, Object.entries(deck.cards).sort()])
    if (seen.has(signature)) throw Error(key + ' duplicates ' + seen.get(signature))
    seen.set(signature, key)
    decks[key] = deck
  }
  for (const entrant of standings) for (const side of ['corp', 'runner'] as const) {
    const key = entrant[side]
    if (library[key]?.side !== side) throw Error('Missing ' + side + ' deck for ' + entrant.player)
    if (!decks[key]) add(key, library[key])
  }
  for (const [key, deck] of Object.entries(swiss)) {
    add(key, deck as Deck)
    heldOut.add(key)
  }
  return { decks, heldOut }
}
