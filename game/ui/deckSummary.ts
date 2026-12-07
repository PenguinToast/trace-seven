import { cards, type Card, type Deck } from '../catalog.ts'

function quantity(n: number, noun: string) {
  return `${n || 'no'} ${noun}${n === 1 ? '' : 's'}`
}

export function deckSummary(deck: Deck, t?: (key: string) => string): string {
  const plan = deck.plan?.trim()
  if (plan) return plan

  const identity = cards[deck.identity]
  const entries = Object.entries(deck.cards)
    .filter(([id, n]) => cards[id] && Number.isSafeInteger(n) && n > 0)
    .map(([id, n]) => {
      const card = cards[id]
      const influence = card.influence ?? 0
      const spent = identity?.limit != null && card.faction !== identity.faction ? n * influence : 0
      return { card, n, influence, spent }
    })
  if (!entries.length) return t?.('This deck has no cards yet.') ?? 'This deck has no cards yet.'

  const count = (matches: (card: Card) => boolean) =>
    entries.reduce((total, { card, n }) => total + (matches(card) ? n : 0), 0)
  let composition: string
  if (deck.side === 'runner') {
    const breakers = count(card => card.subtypes.includes('icebreaker'))
    const runs = count(card => card.type === 'event' && card.subtypes.includes('run'))
    composition = t ? t('Icebreakers') + ' ×' + breakers + ' · ' + t('Run events') + ' ×' + runs
      : `${quantity(breakers, 'icebreaker')} to get past ice and ${quantity(runs, 'run event')}`
  } else {
    const agendas = count(card => card.type === 'agenda')
    const ice = count(card => card.type === 'ice')
    composition = t ? t('Agendas') + ' ×' + agendas + ' · ' + t('Ice') + ' ×' + ice
      : `${quantity(agendas, 'agenda')} to score and ${ice ? quantity(ice, 'piece') + ' of ice' : 'no ice'} to defend servers`
  }

  // Highlight the largest influence commitments, then frequently included faction cards.
  const examples = entries.sort((a, b) =>
    b.spent - a.spent || b.n - a.n || b.influence - a.influence || a.card.id.localeCompare(b.card.id, 'en'),
  ).slice(0, 2).map(({ card, n }) => `${card.title} (×${n})`)
  if (t) return [composition, ...examples].join(' · ')
  return `This deck has ${composition}. It includes ${examples.join(' and ')}.`
}
