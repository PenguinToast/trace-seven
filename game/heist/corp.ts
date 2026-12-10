import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import type { Collection, Heist } from './model.ts'
import { commonIce } from './reinforcement.ts'
import { corps, divisionFor, divisions, factionKeys, lineups, nightmareArchives, pairedCentrals, type Division, type CorpKey, type CorpPlan, type IceClass, type Profile } from './plans.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']
// Preserve the original draw order even when a guard table is reordered.
export const guardPool = (guards: Record<IceClass, string>) => classes.map(kind => guards[kind])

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
  recall: {
    prep: 'spin_doctor', finale: 'anoetic_void',
    cards: {
      regenesis: 3, fujii_asset_retrieval: 3, longevity_serum: 1, see_how_they_run: 2,
      anoetic_void: 3, spin_doctor: 3, bladderwort: 2, hedge_fund: 3,
      hansei_review: 3, petty_cash: 3, seamless_launch: 3,
    },
  },
  broadcast: {
    prep: 'balanced_coverage', finale: 'the_holo_man',
    cards: {
      stoke_the_embers: 3, artificial_cryptocrash: 2, tomorrows_headline: 1, freedom_of_information: 3,
      the_holo_man: 2, balanced_coverage: 2, working_prototype: 3, b_1001: 2,
      spin_doctor: 2, oppo_research: 3, hedge_fund: 3, nonequivalent_exchange: 3,
    },
  },
  seizure: {
    prep: 'anthill_excavation_contract', finale: 'amaze_amusements',
    cards: {
      sds_drone_deployment: 2, offworld_office: 3, azef_protocol: 3,
      amaze_amusements: 2, drago_ivanov: 1, retribution: 3, public_trail: 3, anthill_excavation_contract: 3,
      hedge_fund: 3, government_subsidy: 3, nonequivalent_exchange: 3,
    },
  },
  assembly: {
    prep: 'warm_reception', finale: 'vovo_ozetti',
    cards: {
      lightning_laboratory: 3, project_ingatan: 3, architect_deployment_test: 3,
      warm_reception: 2, mercia_b4ll4rd: 3, vovo_ozetti: 3,
      nico_campaign: 3, hedge_fund: 3, red_level_clearance: 3, sprint: 3,
    },
  },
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

// Both possible plans for a division reserve the same three slots. That
// leaves every agenda, starting root and scouted ice count intact.
const specialties: Partial<Record<Division, [string, string]>> = {
  au: ['petty_cash', 'cohort_guidance_program'],
  untaian: ['hedge_fund', 'greasing_the_palm'],
  epiphany: ['nonequivalent_exchange', 'federal_fundraising'],
  synapse: ['nonequivalent_exchange', 'daily_quest'],
  bangun: ['government_subsidy', 'hostile_architecture'],
  zwicky: ['government_subsidy', 'red_level_clearance'],
  leo: ['sprint', 'calvin_b4l3y'],
  thule: ['sprint', 'refuge_campaign'],
}

// Draw the faction independently of the plan and ice. A new heist
// always faces a different faction, including after an abandonment.
export function drawCorp(seed: string, last?: CorpKey): CorpKey {
  const pool = factionKeys.filter(id => id !== last)
  const draw = createHash('sha256').update('heist-corp/' + seed).digest().readUInt32BE()
  return pool[draw % pool.length]
}

// First contact teaches the original identity. On return visits, sample
// unseen divisions first. This draw is independent of the hidden plan and ice.
export function drawOpponent(seed: string, c: Collection, last?: CorpKey) {
  const corp = drawCorp(seed, last)
  const team = lineups[corp]
  const fresh = team.filter(id => c.opposition?.[id] === undefined)
  const pool = fresh.length ? fresh : team
  const draw = createHash('sha256').update('heist-division/' + seed).digest().readUInt32BE()
  const division = fresh.includes(corp) ? corp : pool[draw % pool.length]
  return { corp, division }
}

export function fromDraw(draw: Buffer, division: Division): Profile {
  const { plans } = divisions[division]
  return { plan: plans[draw[6] % plans.length], ice: classes[draw[0] % classes.length] }
}

export function profile(seed: string, division: Division = 'jinteki') {
  return fromDraw(createHash('sha256').update(seed).digest(), division)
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
  return [...guardPool(common), ...specialist[ice]]
}

export function corpDeal(h: Heist, draw: Buffer) {
  const faction = h.corp ?? 'jinteki'
  const division = divisionFor(h)
  const { plan, ice } = fromDraw(draw, division)
  const { common, specialist } = defenses[faction]
  const list = lists[plan]
  // All jobs in an existing heist must keep the deck that was scouted.
  const cards = { ...(h.edition === 3 ? list.original : list.cards) }
  if (plan === 'overwrite' && nightmareArchives(h)) {
    delete cards.nico_campaign
    cards.nightmare_archive = 3
  }
  const swap = specialties[division]
  if (swap) {
    const [out, incoming] = swap
    cards[incoming] = cards[out]
    delete cards[out]
  }
  for (const id of guardPool(common)) cards[id] = 2
  for (const id of specialist[ice]) cards[id] = 3
  const corp: Deck = {
    name: corps[faction].name, side: 'corp', format: 'open',
    identity: divisions[division].identity, cards,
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
