import { cardLabel } from './cards/names.ts'
import type { Language } from './i18n/translator.ts'
import { printedInfluence, outOfFaction, freeProgramCopy, cards, type Card, type Deck } from '../catalog.ts'

export function deckSummary(deck: Deck, { t, title }: Pick<Language, 't' | 'title'>): string {
  const plan = deck.plan?.trim()
  if (plan) return plan

  const identity = cards[deck.identity]
  const entries = Object.entries(deck.cards)
    .filter(([id, n]) => cards[id] && Number.isSafeInteger(n) && n > 0)
    .map(([id, n]) => {
      const card = cards[id]
      const influence = printedInfluence(card, deck.cards)
      const spent = identity?.limit != null && outOfFaction(identity, card) ? (n - +freeProgramCopy(identity.id, card)) * influence : 0
      return { card, n, influence, spent }
    })
  if (!entries.length) return t('This deck has no cards yet.')

  const count = (matches: (card: Card) => boolean) =>
    entries.reduce((total, { card, n }) => total + (matches(card) ? n : 0), 0)
  let composition: string
  if (deck.side === 'runner') {
    const breakers = count(card => card.subtypes.includes('icebreaker'))
    const runs = count(card => card.type === 'event' && card.subtypes.includes('run'))
    composition = t('Icebreakers') + ' ×' + breakers + ' · ' + t('Run events') + ' ×' + runs
  } else {
    const agendas = count(card => card.type === 'agenda')
    const ice = count(card => card.type === 'ice')
    composition = t('Agendas') + ' ×' + agendas + ' · ' + t('Ice') + ' ×' + ice
  }

  // Highlight the largest influence commitments, then frequently included faction cards.
  const examples = entries.sort((a, b) =>
    b.spent - a.spent || b.n - a.n || b.influence - a.influence || a.card.id.localeCompare(b.card.id, 'en'),
  ).slice(0, 2).map(({ card, n }) => `${cardLabel(title(card))} (×${n})`)
  return [composition, ...examples].join(' · ')
}
