import { catalogKey, type Translate } from '../i18n/messages.ts'

import { display } from '../i18n/slots.ts'
import { cardFactions, factions, type Card } from '../../catalog.ts'
export { factions }

export const factionName = (id: string) => factions[id] ?? (id === 'adam' ? 'Adam' : id === 'apex' ? 'Apex' : id === 'mako' ? 'Mako' : id === 'sunny_lebeau' ? 'Sunny Lebeau' : 'Neutral')
export const printedFactions = (card: Card, t: Translate) =>
  display(cardFactions(card).map(f => t(factionName(f))).join(' / '))
export const prettify = (s: string) => s === 'ai' || s === 'ap' ? s.toUpperCase()
  : s.replaceAll('_', ' ').replace(/\b\w/g, ch => ch.toUpperCase())

// Subtype keys are lowercase. "ai" describes an icebreaker while
// "AI" is the computer opponent.
export function typeLabel(type: string, t: Translate) {
  const label = t(catalogKey(type))
  return label === type ? prettify(type) : label
}
