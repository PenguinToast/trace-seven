import { validate, type Deck } from '../catalog.ts'
import { library } from '../lists.ts'

// Preserve the quantities and identity of the original list.
// Older benchmarks sometimes need a wider card pool for an imported playset.
export function substitutePlaysets(base: string, swaps: Record<string, string>, format = library[base].format): Deck {
  const deck = structuredClone(library[base])
  deck.format = format
  for (const [out, into] of Object.entries(swaps)) {
    if (!deck.cards[out] || deck.cards[into]) throw Error('Invalid substitution in ' + base + ': ' + out + ' → ' + into)
    deck.cards[into] = deck.cards[out]
    delete deck.cards[out]
  }
  const errors = validate(deck)
  if (errors.length) throw Error(base + ' + ' + Object.values(swaps).join(', ') + ': ' + errors.join(', '))
  return deck
}

export function scoringLists(): Record<string, Deck> {
  const extra: Record<string, Deck> = {}
  // Test the same slot with either operation across different agenda lengths,
  // install triggers, advancement refunds and sources of Archives cards.
  const slots = {
    'spar-jinteki': 'predictive_planogram',
    'adv-jinteki': 'mindscaping',
    doubleblind: 'seamless_launch',
    'spar-weyland': 'sprint',
    'adv-nbn': 'predictive_planogram',
    nrdb92328: 'petty_cash',
  }
  for (const [base, slot] of Object.entries(slots))
    for (const route of ['mitosis', 'kakurenbo'])
      extra['bench-' + route + '-' + base] = substitutePlaysets(base, { [slot]: route })

  // A second identity for the outside-HQ reward, preserving agenda points.
  extra['bench-kakurenbo-blackout'] = substitutePlaysets('blackout', {
    freedom_of_information: 'stoke_the_embers', end_of_the_line: 'kakurenbo',
  })
  extra['bench-both-doubleblind'] = substitutePlaysets('doubleblind', {
    seamless_launch: 'mitosis', mindscaping: 'kakurenbo',
  })
  extra['bench-both-nrdb92328'] = substitutePlaysets('nrdb92328', {
    oppo_research: 'mitosis', mindscaping: 'kakurenbo',
  })

  // Keep income from protected remotes without the advancement payoff.
  for (const base of ['adv-hb', 'adv-nbn', 'undertow'])
    extra['bench-income-' + base] = substitutePlaysets(base, { hedge_fund: 'fully_operational' })
  extra['bench-income-nrdb99046'] = substitutePlaysets('nrdb99046', { flood_the_market: 'hedge_fund' })
  extra['bench-kakurenbo-nrdb99046'] = substitutePlaysets('nrdb99046', { flood_the_market: 'kakurenbo' })
  return extra
}
