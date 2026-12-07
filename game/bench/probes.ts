import { validate, type Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { Side } from '../types.ts'

// Vary the package without changing identity, deck size or format. These
// test-only lists are never registered as playable presets.
function variant(base: string, replacements: Record<string, string>) {
  const deck = structuredClone(library[base])
  for (const [from, to] of Object.entries(replacements)) {
    if (!deck.cards[from] || deck.cards[to]) throw Error('Invalid swap in ' + base)
    deck.cards[to] = deck.cards[from]
    delete deck.cards[from]
  }
  const errors = validate(deck)
  if (errors.length) throw Error(base + ': ' + errors.join(', '))
  return deck
}
export const decks: Record<string, Deck> = {
  ...library,
  horizontal: variant('spar-hb', { predictive_planogram: 'fully_operational', hansei_review: 'flood_the_market' }),
  hypoxia: variant('spar-nbn', { retribution: 'hypoxia', ballista: 'whitespace' }),
  dive: variant('spar-shaper', { conduit: 'deep_dive' }),
  chain: variant('spar-anarch', { wildcat_strike: 'chain_reaction' }),
}
// Each probe tracks the same signature cards from hand to legal offer to
// selected play. It does not assume that every legal play would be good.
export const probes: Record<string, string[]> = {
  'spar-hb': ['nanomanagement'], 'spar-nbn': ['retribution'],
  switchyard: ['pharos', 'envelopment'], 'adv-jinteki': ['mindscaping'],
  'adv-nbn': ['the_holo_man'], nrdb99046: ['fully_operational', 'flood_the_market'],
  horizontal: ['fully_operational', 'flood_the_market'], hypoxia: ['hypoxia'],
  'spar-anarch': ['gourmand'], 'spar-shaper': ['conduit'],
  'adv-anarch': ['chastushka'], 'adv-criminal': ['malandragem'],
  sidechannel: ['mu_safecracker'], nrdb98898: ['audrey_v2'],
  dive: ['deep_dive'], chain: ['chain_reaction'],
}
export function group(side: Side) {
  const ids = Object.keys(probes).filter(id => decks[id].side === side)
  const filter = process.env[side.toUpperCase()]
  if (!filter) return ids
  const selected = [...new Set(filter.trim().split(/[ ,]+/))]
  if (!selected.every(key => ids.includes(key))) throw Error('Unknown ' + side + ' probe: ' + filter)
  return selected
}
