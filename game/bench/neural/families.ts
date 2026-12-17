import { cards, validate, type Deck } from '../../catalog.ts'
import { library } from '../../lists.ts'
import type { Side } from '../../types.ts'

export type Split = 'dev' | 'confirm'
type Recipe = [
  identity: string, base: string, donor: string, types: string,
  coreOut: string, coreIn: string, alternateOut: string, alternateIn: string,
]

// Frozen before games. Combine whole packages from two in-faction decks,
// then change an agenda for another worth the same points, or a breaker
// for one in the same role. B swaps one additional ice or run event.
// Keep family membership independent of the pilots and of any scores.
const recipes: Record<Split, Recipe[]> = {
  dev: [
    ['leo_construction_labor_solutions', 'undertow', 'worlds26-07-corp', 'ice,agenda', 'let_them_dream', 'orbital_superiority', 'bran_1_0', 'hagen'],
    ['issuaq_adaptics_sustaining_diversity', 'spar-jinteki', 'worlds26-02-corp', 'ice,agenda', 'regenesis', 'superconducting_hub', 'anemone', 'karuna'],
    ['nbn_reality_plus', 'blackout', 'worlds26-05-corp', 'ice,agenda', 'kingmaking', 'remastered_edition', 'ping', 'capacitor'],
    ['nuvem_sa_law_of_the_land', 'worlds26-06-corp', 'worlds26-08-corp', 'ice', 'the_basalt_spire', 'send_a_message', 'event_horizon', 'lamplighter'],
    ['mirrormorph_endless_iteration', 'adv-hb', 'nrdb99046', 'ice,operation', 'melies_city_luxury_line', 'vulnerability_audit', 'ablative_barrier', 'hagen'],
    ['a_teia_ip_recovery', 'doubleblind', 'worlds26-02-corp', 'ice,agenda', 'fujii_asset_retrieval', 'send_a_message', 'anemone', 'lamplighter'],
    ['epiphany_analytica_nations_undivided', 'blackout', 'worlds26-13-corp', 'ice,agenda', 'embedded_reporting', 'artificial_cryptocrash', 'piranhas', 'n_pot'],
    ['earth_station_sea_headquarters', 'adv-weyland', 'worlds26-14-corp', 'ice,agenda', 'azef_protocol', 'let_them_dream', 'event_horizon', 'lamplighter'],
    ['poetri_luxury_brands_all_the_rage', 'undertow', 'nrdb99046', 'ice,asset,upgrade', 'salvo_testing', 'vulnerability_audit', 'ablative_barrier', 'palisade'],
    ['pt_untaian_lifes_building_blocks', 'worlds26-16-corp', 'adv-jinteki', 'ice,operation', 'fujii_asset_retrieval', 'send_a_message', 'anemone', 'tithe'],
    ['nebula_talent_management_making_stars', 'adv-nbn', 'worlds26-03-corp', 'ice,operation', 'kingmaking', 'artificial_cryptocrash', 'ping', 'palisade'],
    ['weyland_consortium_built_to_last', 'spar-weyland', 'adv-weyland', 'ice', 'off_the_books', 'let_them_dream', 'afshar', 'whitespace'],
    ['muslihat_multifarious_marketeer', 'worlds26-14-runner', 'docklands', 'program,event', 'unity', 'cats_cradle', 'tread_lightly', 'always_have_a_backup_plan'],
    ['esa_afontov_eco_insurrectionist', 'adv-anarch', 'worlds26-08-runner', 'program,resource', 'rising_tide', 'banner', 'finality', 'bahia_bands'],
    ['captain_padma_isbister_intrepid_explorer', 'worlds26-11-runner', 'adv-shaper', 'program,hardware', 'carmen', 'echelon', 'burner', 'beta_build'],
    ['barry_baz_wong_tri_maf_veteran', 'worlds26-15-runner', 'docklands', 'program,resource', 'carmen', 'afterimage', 'bahia_bands', 'jailbreak'],
    ['ryo_phoenix_ono_out_of_the_ashes', 'worlds26-04-runner', 'adv-anarch', 'program,hardware', 'abaasy', 'buzzsaw', 'pinhole_threading', 'overclock'],
    ['hiram_0mission_svensson_shadow_of_the_past', 'worlds26-09-runner', 'adv-shaper', 'program,resource', 'carmen', 'orca', 'joy_ride', 'into_the_depths'],
    ['mercury_chrome_libertador', 'sidechannel', 'worlds26-02-runner', 'program,resource', 'revolver', 'carmen', 'jailbreak', 'always_have_a_backup_plan'],
    ['rene_loup_arcemont_party_animal', 'worlds26-10-runner', 'spar-anarch', 'program,resource', 'rising_tide', 'banner', 'privileged_access', 'jailbreak'],
    ['arissana_rocha_nahu_street_artist', 'worlds26-03-runner', 'depthsounder', 'program,event', 'carmen', 'echelon', 'joy_ride', 'beta_build'],
    ['muslihat_multifarious_marketeer', 'adv-criminal', 'worlds26-02-runner', 'program,hardware', 'curupira', 'marjanah', 's_dobrado', 'window_of_opportunity'],
    ['rene_loup_arcemont_party_animal', 'worlds26-10-runner', 'adv-anarch', 'program,resource', 'begemot', 'corsair', 'privileged_access', 'jailbreak'],
    ['tao_salonga_telepresence_magician', 'spar-shaper', 'worlds26-03-runner', 'program,resource', 'revolver', 'echelon', 'jailbreak', 'into_the_depths'],
  ],
  confirm: [
    ['thunderbolt_armaments_peace_through_power', 'worlds26-09-corp', 'undertow', 'ice,agenda', 'ontological_dependence', 'orbital_superiority', 'hakarl_1_0', 'hagen'],
    ['au_co_the_gold_standard_in_clones', 'worlds26-16-corp', 'spar-jinteki', 'ice,operation', 'fujii_asset_retrieval', 'vulnerability_audit', 'diviner', 'whitespace'],
    ['synapse_global_faster_than_thought', 'worlds26-12-corp', 'adv-nbn', 'ice,operation', 'next_big_thing', 'vulnerability_audit', 'ping', 'paywall'],
    ['ob_superheavy_logistics_extract_export_excel', 'highwater', 'worlds26-15-corp', 'ice,agenda', 'slash_and_burn_agriculture', 'kimberlite_field', 'event_horizon', 'lamplighter'],
    ['haas_bioroid_precision_design', 'adv-hb', 'worlds26-11-corp', 'ice,agenda', 'melies_city_luxury_line', 'vulnerability_audit', 'drafter', 'bloop'],
    ['hyoubu_institute_absolute_clarity', 'doubleblind', 'worlds26-16-corp', 'ice,operation', 'fujii_asset_retrieval', 'send_a_message', 'anemone', 'lamplighter'],
    ['gamenet_where_dreams_are_real', 'adv-nbn', 'spar-nbn', 'ice,asset,upgrade', 'kingmaking', 'freedom_of_information', 'ballista', 'starlit_knight'],
    ['bangun_when_disaster_strikes', 'adv-weyland', 'worlds26-06-corp', 'ice,asset,upgrade', 'azef_protocol', 'let_them_dream', 'event_horizon', 'lamplighter'],
    ['thule_subsea_safety_below', 'adv-hb', 'worlds26-09-corp', 'ice,operation', 'melies_city_luxury_line', 'send_a_message', 'm_i_c', 'sleipnir'],
    ['jinteki_restoring_humanity', 'spar-jinteki', 'adv-jinteki', 'ice,operation', 'sericulture_expansion', 'flower_sermon', 'anemone', 'phoneutria'],
    ['pravdivost_consulting_political_solutions', 'adv-nbn', 'worlds26-13-corp', 'ice,agenda', 'embedded_reporting', 'freedom_of_information', 'piranhas', 'funhouse'],
    ['the_zwicky_group_invisible_hands', 'highwater', 'adv-weyland', 'ice,agenda', 'sds_drone_deployment', 'the_basalt_spire', 'afshar', 'descent'],
    ['az_mccaffrey_mechanical_prodigy', 'docklands', 'worlds26-02-runner', 'program,resource', 'curupira', 'makler', 'tread_lightly', 's_dobrado'],
    ['sebastiao_souza_pessoa_activist_organizer', 'spar-anarch', 'nrdb98898', 'program,resource', 'rising_tide', 'begemot', 'jailbreak', 'bahia_bands'],
    ['magdalene_keino_chemutai_cryptarchitect', 'worlds26-03-runner', 'adv-shaper', 'program,resource', 'euler', 'hyperbaric', 'pinhole_threading', 'overclock'],
    ['virtual_intelligence_p_i_you_can_call_me_vic', 'worlds26-14-runner', 'sidechannel', 'program,resource', 'afterimage', 'carmen', 'pinhole_threading', 'overclock'],
    ['topan_ormas_leader', 'snowmelt', 'spar-anarch', 'program,resource', 'carmen', 'boi_tata', 'finality', 'raindrops_cut_stone'],
    ['dewi_subrotoputri_pedagogical_dhalang', 'worlds26-11-runner', 'depthsounder', 'program', 'gauss', 'pressure_spike', 'burner', 'beta_build'],
    ['zahya_sadeghi_versatile_smuggler', 'worlds26-02-runner', 'conduit', 'program,resource', 'marjanah', 'makler', 'pinhole_threading', 'overclock'],
    ['topan_ormas_leader', 'worlds26-08-runner', 'snowmelt', 'program,resource', 'carmen', 'boi_tata', 'privileged_access', 'charm_offensive'],
    ['lat_ethical_freelancer', 'worlds26-06-runner', 'depthsounder', 'program,resource', 'carmen', 'living_mural', 'pinhole_threading', 'burner'],
    ['zahya_sadeghi_versatile_smuggler', 'nightshift', 'worlds26-15-runner', 'program,resource', 'revolver', 'afterimage', 'jailbreak', 'always_have_a_backup_plan'],
    ['sebastiao_souza_pessoa_activist_organizer', 'worlds26-08-runner', 'worlds26-04-runner', 'program,event', 'rising_tide', 'banner', 'pinhole_threading', 'chastushka'],
    ['magdalene_keino_chemutai_cryptarchitect', 'worlds26-09-runner', 'spar-shaper', 'program,hardware', 'rising_tide', 'pressure_spike', 'joy_ride', 'overclock'],
  ],
}

function exchange(list: Deck['cards'], out: string, into: string) {
  if (!list[out] || list[into]) throw Error('Invalid evaluation slot ' + out + ' → ' + into)
  list[into] = list[out]
  delete list[out]
}

export function familyLists(split: Split, side: Side): Deck[] {
  const groups = recipes[split].filter(([identity]) => cards[identity].side === side)
  const lists: Deck[] = []
  for (const version of ['a', 'b']) {
    for (let i = 0; i < groups.length; i++) {
      // With 12 families, offset the second Runner list by six. The first
      // six rounds sample every family pairing exactly once.
      const offset = side === 'runner' && version === 'b' ? groups.length / 2 : 0
      const index = (i + offset) % groups.length
      const [identity, base, donor, types, out, into, altOut, altIn] = groups[index]
      const take = types.split(',')
      const list: Deck['cards'] = {}
      for (const source of [base, donor]) {
        for (const [key, n] of Object.entries(library[source].cards)) {
          if (take.includes(cards[key].type) === (source === donor)) list[key] = n
        }
      }
      exchange(list, out, into)
      if (version === 'b') exchange(list, altOut, altIn)
      const name = [split, side, index + 1, version].join('-')
      const deck = { name, side, format: 'standard', identity, cards: list }
      const errors = validate(deck)
      if (errors.length) throw Error(name + ': ' + errors.join(', '))
      lists.push(deck)
    }
  }
  return lists
}
