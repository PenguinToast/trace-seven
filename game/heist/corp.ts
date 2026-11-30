import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import type { Heist } from './model.ts'
import { corpPlans, type CorpPlan, type IceClass, type Profile } from './plans.ts'

const plans: CorpPlan[] = ['assets', 'damage', 'rush']
const classes: IceClass[] = ['barrier', 'code gate', 'sentry']

// Every list has 44 cards and 18 points. Only the 15 ice slots depend
// on the second draw. Two copies of each common defense plus nine
// specialist slots put 11 of 15 in the class reported by R&D.
const common = { barrier: 'palisade', 'code gate': 'n_pot', sentry: 'karuna' }
const specialist = {
  barrier: ['boto', 'semak_samun', 'ivik'],
  'code gate': ['mestnichestvo', 'afshar', 'whitespace'],
  sentry: ['ballista', 'anemone', 'saisentan'],
}
const lists: Record<CorpPlan, { prep: string; finale: string; cards: Deck['cards']; original: Deck['cards'] }> = {
  assets: {
    cards: {
      longevity_serum: 1, project_yagi_uda: 3, hybrid_release: 1, let_them_dream: 3, send_a_message: 1,
      nico_campaign: 3, regolith_mining_license: 3, public_health_portal: 3, bladderwort: 3,
      magistrate_revontulet: 3, cohort_guidance_program: 3, flood_the_market: 2,
    },
    prep: 'nico_campaign', finale: 'public_health_portal',
    original: {
      longevity_serum: 1, project_yagi_uda: 3, hybrid_release: 1, let_them_dream: 3, send_a_message: 1,
      nico_campaign: 3, regolith_mining_license: 3, public_health_portal: 3, bladderwort: 3, spin_doctor: 3,
      hedge_fund: 3, flood_the_market: 2,
    },
  },
  damage: {
    cards: {
      sting: 3, fujii_asset_retrieval: 3, project_yagi_uda: 1, offworld_office: 2,
      phat_gioan_baotixita: 1, reaper_function: 2, urtica_cipher: 2, spin_doctor: 3,
      hedge_fund: 3, hansei_review: 3, mindscaping: 3, petty_cash: 3,
    },
    prep: 'urtica_cipher', finale: 'phat_gioan_baotixita',
    original: {
      sting: 2, fujii_asset_retrieval: 2, project_yagi_uda: 2, offworld_office: 3,
      phat_gioan_baotixita: 1, reaper_function: 2, regolith_mining_license: 3, urtica_cipher: 3, nico_campaign: 3,
      hedge_fund: 3, hansei_review: 3, anoetic_void: 2,
    },
  },
  rush: {
    cards: {
      longevity_serum: 1, project_yagi_uda: 3, sericulture_expansion: 3, send_a_message: 1, hybrid_release: 1,
      la_costa_grid: 3, seamless_launch: 3, hedge_fund: 3,
      hansei_review: 3, predictive_planogram: 3, petty_cash: 3, red_level_clearance: 2,
    },
    prep: 'la_costa_grid', finale: 'la_costa_grid',
    original: {
      longevity_serum: 1, project_yagi_uda: 3, sericulture_expansion: 3, send_a_message: 1, hybrid_release: 1,
      la_costa_grid: 3, seamless_launch: 3, nico_campaign: 3, hedge_fund: 3,
      hansei_review: 3, predictive_planogram: 3, anoetic_void: 2,
    },
  },
}

function fromDraw(draw: Buffer): Profile {
  return { plan: plans[draw[6] % plans.length], ice: classes[draw[0] % classes.length] }
}

export function profile(seed: string) {
  return fromDraw(createHash('sha256').update(seed).digest())
}

export function corpIce(draw: Buffer) {
  const { ice } = fromDraw(draw)
  return [...Object.values(common), ...specialist[ice]]
}

export function corpDeal(h: Heist, draw: Buffer) {
  const { plan, ice } = fromDraw(draw)
  const list = lists[plan]
  // All jobs in an existing heist must keep the deck that was scouted.
  const cards = { ...(h.edition === 3 ? list.original : list.cards) }
  for (const id of Object.values(common)) cards[id] = 2
  for (const id of specialist[ice]) cards[id] = 3
  const corp: Deck = {
    name: 'Jinteki', side: 'corp', format: 'open',
    identity: corpPlans[plan].identity, cards,
  }
  const remote = {
    id: 'remote1',
    ice: [specialist[ice][0]],
    root: [h.job === 'hq' ? list.finale : list.prep],
  }
  // Keep the intro predictable. Later, one prep central previews the
  // specialist ice, so even a failed breach can give the Runner a clue.
  const guards = h.attempt === 1 ? common : { ...common, [ice]: specialist[ice][1] }
  return { corp, remote, guards }
}
