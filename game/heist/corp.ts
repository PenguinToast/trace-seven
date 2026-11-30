import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import type { Heist } from './model.ts'
import { commonIce } from './reinforcement.ts'
import { corps, pairedCentrals, type CorpKey, type CorpPlan, type IceClass, type Profile } from './plans.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']

// Every list has 44 cards and 18 points. Only the 15 ice slots depend
// on the second draw. Two copies of each common defense plus nine
// specialist slots put 11 of 15 in the class reported by R&D.
const defenses = {
  jinteki: {
    common: commonIce.jinteki,
    specialist: {
      barrier: ['boto', 'semak_samun', 'ivik'],
      'code gate': ['mestnichestvo', 'afshar', 'whitespace'],
      sentry: ['ballista', 'anemone', 'saisentan'],
    },
  },
  nbn: {
    common: commonIce.nbn,
    specialist: {
      barrier: ['ping', 'capacitor', 'paywall'],
      'code gate': ['funhouse', 'virtual_service_agent', 'mestnichestvo'],
      sentry: ['doomscroll', 'f2p', 'starlit_knight'],
    },
  },
  weyland: {
    common: commonIce.weyland,
    specialist: {
      barrier: ['akhet', 'tree_line', 'logjam'],
      'code gate': ['syailendra', 'afshar', 'tocsin'],
      sentry: ['colossus', 'stavka', 'hammer'],
    },
  },
  hb: {
    common: commonIce.hb,
    specialist: {
      barrier: ['hakarl_1_0', 'reverb', 'bran_1_0'],
      'code gate': ['m_i_c', 'pulse', 'sleipnir'],
      sentry: ['ansel_1_0', 'bumi_1_0', 'jaguarundi'],
    },
  },
}
const lists: Record<CorpPlan, { prep: string; finale: string; cards: Deck['cards']; original?: Deck['cards'] }> = {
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
  blackout: {
    prep: 'amaze_amusements', finale: 'drago_ivanov',
    cards: {
      tomorrows_headline: 1, orbital_superiority: 3, offworld_office: 2, embedded_reporting: 3,
      drago_ivanov: 1, amaze_amusements: 2, oppo_research: 2, end_of_the_line: 1,
      hedge_fund: 3, predictive_planogram: 3, nonequivalent_exchange: 3, spin_doctor: 3, regolith_mining_license: 2,
    },
  },
  paywall: {
    prep: 'daily_quest', finale: 'magistrate_revontulet',
    cards: {
      bellona: 2, artificial_cryptocrash: 3, embedded_reporting: 2, tomorrows_headline: 1,
      magistrate_revontulet: 1, daily_quest: 3, spin_doctor: 3, backroom_machinations: 1,
      public_trail: 2, hedge_fund: 3, predictive_planogram: 3, nonequivalent_exchange: 3, ubiquitous_vig: 2,
    },
  },
  demolition: {
    prep: 'regolith_mining_license', finale: 'clearinghouse',
    cards: {
      azef_protocol: 3, off_the_books: 2, above_the_law: 1, sacrifice_zone_expansion: 3,
      clearinghouse: 3, hostile_architecture: 2, regolith_mining_license: 3, wall_to_wall: 1,
      measured_response: 2, hedge_fund: 3, government_subsidy: 3, extract: 3,
    },
  },
  fortress: {
    prep: 'ubiquitous_vig', finale: 'cayambe_grid',
    cards: {
      off_the_books: 3, kimberlite_field: 2, offworld_office: 3, above_the_law: 1,
      cayambe_grid: 3, wall_to_wall: 3, ubiquitous_vig: 3, hedge_fund: 3,
      government_subsidy: 3, petty_cash: 3, extract: 2,
    },
  },
  skunkworks: {
    prep: 'otto_campaign', finale: 'manegarm_skunkworks',
    cards: {
      project_vacheron: 2, project_ingatan: 3, luminal_transubstantiation: 1, architect_deployment_test: 2,
      manegarm_skunkworks: 3, nico_campaign: 3, otto_campaign: 3, seamless_launch: 3,
      hedge_fund: 3, red_level_clearance: 3, sprint: 3,
    },
  },
  overwrite: {
    prep: 'cerebral_overwriter', finale: 'djupstad_grid',
    cards: {
      salvo_testing: 2, ontological_dependence: 3, project_ingatan: 3,
      djupstad_grid: 3, cerebral_overwriter: 3, nico_campaign: 3, nanoetching_matrix: 3,
      hedge_fund: 3, red_level_clearance: 3, sprint: 3,
    },
  },
}

// Draw the faction independently of the plan and ice. A new heist
// always faces a different faction, including after an abandonment.
export function drawCorp(seed: string, last?: CorpKey): CorpKey {
  const pool = (Object.keys(corps) as CorpKey[]).filter(id => id !== last)
  const draw = createHash('sha256').update('heist-corp/' + seed).digest().readUInt32BE()
  return pool[draw % pool.length]
}

export function fromDraw(draw: Buffer, faction: CorpKey): Profile {
  const { plans } = corps[faction]
  return { plan: plans[draw[6] % plans.length], ice: classes[draw[0] % classes.length] }
}

export function profile(seed: string, faction: CorpKey = 'jinteki') {
  return fromDraw(createHash('sha256').update(seed).digest(), faction)
}

// These plans spend both copies of a secondary class on the centrals.
// The scoring remote still starts behind specialist ice.
export function pairedGuard(h: Heist, { plan, ice }: Profile) {
  if (!pairedCentrals(h, plan)) return
  return defenses[h.corp ?? 'jinteki'].common[ice === 'barrier' ? 'code gate' : 'barrier']
}

export function corpIce(draw: Buffer, faction: CorpKey) {
  const { ice } = fromDraw(draw, faction)
  const { common, specialist } = defenses[faction]
  return [...Object.values(common), ...specialist[ice]]
}

export function corpDeal(h: Heist, draw: Buffer) {
  const faction = h.corp ?? 'jinteki'
  const { plan, ice } = fromDraw(draw, faction)
  const { common, specialist } = defenses[faction]
  const list = lists[plan]
  // All jobs in an existing heist must keep the deck that was scouted.
  const cards = { ...(h.edition === 3 ? list.original : list.cards) }
  if ((h.edition ?? 0) >= 6 && h.security >= 3 && plan === 'overwrite') {
    delete cards.nico_campaign
    cards.nightmare_archive = 3
  }
  for (const id of Object.values(common)) cards[id] = 2
  for (const id of specialist[ice]) cards[id] = 3
  const corp: Deck = {
    name: corps[faction].name, side: 'corp', format: 'open',
    identity: corps[faction].identity, cards,
  }
  const remote = {
    id: 'remote1',
    ice: [specialist[ice][0]],
    root: [h.job === 'hq' ? list.finale : list.prep],
  }
  // Archives and HQ don't require a decoder. Make the optional Warehouse
  // breach demand another route past the ice on these easier approaches.
  if (h.attempt > 1 && h.job === 'warehouse' && (faction === 'nbn' || faction === 'weyland'))
    remote.ice.unshift(common['code gate'])
  // Keep the intro predictable. Later, one prep central previews the
  // specialist ice, so even a failed breach can give the Runner a clue.
  const guards = h.attempt === 1 ? common : { ...common, [ice]: specialist[ice][1] }
  return { corp, remote, guards }
}
