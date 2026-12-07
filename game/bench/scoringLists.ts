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

// Enrich for actual Archives rescues without seeding Archives or changing the
// pilots. No Stoke the Embers in HQ. Each Corp can score a short agenda off
// the install, and each Runner can put agendas into Archives during play.
export function recoveryLists(): { corps: Record<string, Deck>; runners: Record<string, Deck> } {
  return {
    corps: {
      'recover-mirror': substitutePlaysets('mirror', {
        seamless_launch: 'kakurenbo', offworld_office: 'sericulture_expansion', superconducting_hub: 'hybrid_release',
      }, 'standard'),
      'recover-adv-jinteki': substitutePlaysets('adv-jinteki', {
        spin_doctor: 'kakurenbo', regenesis: 'hybrid_release',
      }),
      'recover-spar-hb': substitutePlaysets('spar-hb', {
        hansei_review: 'kakurenbo', superconducting_hub: 'elivagar_bifurcation',
      }),
      'recover-undertow': substitutePlaysets('undertow', { afshar: 'kakurenbo' }),
      'recover-adv-nbn': substitutePlaysets('adv-nbn', {
        nico_campaign: 'kakurenbo', stoke_the_embers: 'freedom_of_information',
      }),
      'recover-spar-weyland': substitutePlaysets('spar-weyland', { sprint: 'kakurenbo' }),
    },
    runners: {
      'adv-anarch': library['adv-anarch'],
      snowmelt: library.snowmelt,
      'mill-spar-anarch': substitutePlaysets('spar-anarch', { jailbreak: 'stargate' }),
      'mill-adv-criminal': substitutePlaysets('adv-criminal', { s_dobrado: 'stargate' }),
      'mill-depthsounder': substitutePlaysets('depthsounder', { bravado: 'stargate' }),
      'mill-nrdb92519': substitutePlaysets('nrdb92519', { pinhole_threading: 'stargate' }),
    },
  }
}
