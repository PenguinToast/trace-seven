import { catalogKey, msg, serverName, type Message } from '../../engine/messages.ts'
import { baseDesign } from '../../reboot.ts'
import type { Face } from '../../types.ts'

type ActionRow<T> = { owner?: T; ownerShort?: T; passiveRow?: T }
type Reminder = ActionRow<Message> & { short: Message; wide: Message }

// The short version singles out the rule most likely to change the next
// play. When the owner's action button already names the effect, use the
// extra space to explain its timing, cost or interaction with a passive.
const label = (key: string) => msg(catalogKey(key))
const cue = (short: string, wide = short, action?: ActionRow<string>): Reminder => ({
  short: label(short), wide: label(wide),
  owner: action?.owner ? label(action.owner) : undefined,
  ownerShort: action?.ownerShort ? label(action.ownerShort) : undefined,
  passiveRow: action?.passiveRow ? label(action.passiveRow) : undefined,
})

const facility = (effect: string) => cue(effect, effect, { passiveRow: 'Flipped' })

const campus = (server: string): Reminder => ({
  short: msg('Recover on {0}', serverName(server)),
  wide: msg('Flip on {0} to recover a card', serverName(server)),
})

// Use only the public face. Every secret Méliès choice shares face 0 until
// a successful run on a central reveals which campus the Corp chose.
const reminders: Record<string, Reminder[]> = {
  reboot_chaos_theory_wunderkind: [cue('Memory +2')],
  reboot_nbn_the_world_is_yours: [cue('Hand limit +3')],
  reboot_exile_streethawk: [cue('Install program from heap → draw 2')],
  reboot_grndl_power_unleashed: [cue('Start with 12₡ and 1 bad pub')],
  reboot_nisei_division_the_next_generation: [cue('Psi bids revealed +2₡')],
  reboot_leela_patel_trained_pragmatist: [cue('Corp chooses return to HQ')],
  reboot_haarpsichord_studios_entertainment_unleashed: [cue('1 steal per turn outside Archives')],
  reboot_echo_memvaults_reality_reimagined: [cue('Runner turn ends → 2 core'), cue('Runner cannot flatline')],
  reboot_the_horde_defiant_disenfrancistos: [cue('First HQ/R&D success → +1 power')],
  reboot_sizzler_igniting_the_discourse: [cue('Score new title → +1₡, −1 bad pub')],
  reboot_dionysus_bagbiter_luxe_larcenist: [cue('Steal → empty credit pool')],
  reboot_iris_capital_trading_tomorrow: [cue('Start with a rezzed upgrade'), cue('Host 2 assets, rez −1₡')],
  reboot_sonia_nahar_steadfast_salvager: [cue('Shaper programs from heap')],
  reboot_mako_shuusei_black_sheep: [cue('4 virus counters → sabotage')],
  reboot_gandiva_therapeutics_tailored_security: [cue('Wait to score 2-point agendas')],
  asa_group_security_through_vigilance: [cue('First install → install again')],
  kabonesa_wu_netspace_thrillseeker: [cue('Temporary program −1₡', undefined, { owner: 'Temporary program −1₡', ownerShort: 'Temporary program −1₡' })],
  azmari_edtech_shaping_the_future: [cue('Named type → +2₡')],
  '419_amoral_scammer': [cue('Expose first install')],
  sso_industries_fueling_innovation: [cue('Faceup agendas advance ice')],
  freedom_khumalo_crypto_anarchist: [cue('Spend viruses to trash')],
  mti_mwekundu_life_improved: [cue('Approach → add inner ice')],
  nathaniel_gnat_hall_one_of_a_kind: [cue('Grip ≤2 → +1₡')],
  liza_talking_thunder_prominent_legislator: [cue('Central → draw 2, tag')],
  akiko_nisei_head_case: [cue('R&D psi match → +1 access')],
  sportsmetal_go_big_or_go_home: [cue('Agenda → +2₡ or draw 2')],
  saraswati_mnemonics_endless_exploration: [cue('Advance now, rez next turn', undefined, { owner: 'Advance now, rez next turn', ownerShort: 'Advance now, rez next turn' })],
  acme_consulting_the_truth_you_need: [cue('Outer ice → +1 tag')],
  the_outfit_family_owned_and_operated: [cue('Bad publicity → +3₡')],
  sync_everything_everywhere: ['Remove tag +1₡','Trash resource up to −2₡'].map(s => cue(s, s, { owner: s, ownerShort: s })),
  jinteki_biotech_life_imagined: [
    cue('Flip identity', 'Flip identity', { owner: 'Once per game', ownerShort: 'Once per game' }),
    facility('2 net damage'), facility('Shuffle Archives into R&D'), facility('+4 advancement counters'),
  ],
  haas_bioroid_engineering_the_future: [cue('First install +1₡')],
  jinteki_personal_evolution: [cue('Score or steal → 1 net')],
  nbn_making_news: [cue('2₡ for traces')],
  weyland_consortium_building_a_better_world: [cue('Transaction → +1₡')],
  haas_bioroid_stronger_together: [cue('Bioroid strength +1')],
  jinteki_replicating_perfection: [cue('Run a central first')],
  nbn_the_world_is_yours: [cue('Hand limit +1')],
  weyland_consortium_because_we_built_it: [cue('1₡ to advance ice')],
  cerebral_imaging_infinite_frontiers: [cue('Hand limit = pool')],
  custom_biotics_engineered_for_success: [cue('No Jinteki cards')],
  near_earth_hub_broadcast_center: [cue('First new remote → draw 1')],
  the_foundry_refining_the_process: [cue('First ice rez → find a copy')],
  blue_sun_powering_the_future: [cue('Return to HQ for rez cost')],
  industrial_genomics_growing_solutions: [cue('Hidden Archives raise trash cost')],
  harmony_medtech_biomedical_pioneer: [cue('Both win targets −1')],
  nisei_division_the_next_generation: [cue('Psi bids revealed +1₡')],
  tennin_institute_the_secrets_within: [cue('No success → 1 advancement')],
  grndl_power_unleashed: [cue('Start with 10₡ and 1 bad pub')],
  next_design_guarding_the_net: [cue('Start with up to 3 ice')],
  rielle_kit_peddler_transhuman: [cue('First ice encountered +code gate')],
  exile_streethawk: [cue('Install program from heap → draw 1')],
  the_professor_keeper_of_knowledge: [cue('First copy of each program costs no influence')],
  reina_roja_freedom_fighter: [cue('First ice rez +1₡')],
  apex_invasive_predator: [cue('Install facedown')],
  jesminder_sareen_girl_behind_the_curtain: [cue('Each run → prevent 1 tag')],
  nero_severn_information_broker: [cue('Sentry → jack out')],
  null_whistleblower: [cue('Trash from grip → ice −2')],
  alice_merchant_clan_agitator: [cue("First Archives success → trash from HQ")],
  los_data_hijacker: [cue("First ice rez → 2₡")],
  steve_cambridge_master_grifter: [cue('First HQ success → recover 1 of 2')],
  ayla_bios_rahim_simulant_specialist: [cue('Add to grip')],
  khan_savvy_skiptracer: [cue('First pass → install breaker −1₡')],
  ele_smoke_scovak_cynosure_of_the_net: [cue('1₡ for breakers')],
  omar_keung_conspiracy_theorist: [cue('Archives → HQ or R&D')],
  adam_compulsive_hacker: [cue('Start with 3 directives')],
  sunny_lebeau_security_specialist: [cue('2 link')],
  hayley_kaplan_universal_scholar: [cue('Install another of same type')],
  armand_geist_walker_tech_lord: [cue('Trash ability → draw 1')],
  laramy_fisk_savvy_investor: [cue('First central success → Corp draws')],
  edward_kim_humanitys_hammer: [cue('Trash first operation accessed')],
  maxx_maximum_punk_rock: [cue('Trash top 2, draw 1')],
  valencia_estevez_the_angel_of_cayambe: [cue('Corp starts with 1 bad pub')],
  nasir_meidan_cyber_explorer: [cue('New ice → pool = rez cost')],
  quetzal_free_spirit: [cue('1 free barrier break')],
  leela_patel_trained_pragmatist: [cue('Score or steal → return to HQ')],
  iain_stirling_retired_spook: [cue('Behind on points +2₡')],
  ken_express_tenma_disappeared_clone: [cue('First run event +1₡')],
  silhouette_stealth_operative: [cue('First HQ success → expose')],
  new_angeles_sol_your_news: [cue('Score or steal → current')],
  spark_agency_worldswide_reach: [cue('First ad rez → Runner −1₡')],
  harishchandra_ent_where_youre_the_star: [cue('Tagged → reveal grip')],
  jemison_astronautics_sacrifice_audacity_success: [cue('Forfeit → advances = points + 1')],
  aginfusion_new_miracles_for_a_new_world: [cue('Trash unrezzed ice → redirect')],
  seidr_laboratories_destiny_defined: [cue('First click lost in run → Archives to R&D')],
  skorpios_defense_systems_persuasive_power: [cue('Remove 1 trashed Runner card')],
  palana_foods_sustainable_growth: [cue('First Runner draw +1₡')],
  nbn_controlling_the_message: [cue('First installed Corp trash → trace 4')],
  weyland_consortium_builder_of_nations: [cue('First advanced ice encounter ends → 1 meat')],
  jinteki_potential_unleashed: [cue('Net damage → trash top of stack')],
  haas_bioroid_architects_of_tomorrow: [cue('Pass bioroid → rez −4₡')],

  chronos_protocol_selective_mind_mapping: [cue('Pick first net loss')],
  haarpsichord_studios_entertainment_unleashed: [cue('1 steal per turn')],
  cybernetics_division_humanity_upgraded: [cue('Both hand limits −1')],
  argus_security_protection_guaranteed: [cue('Steal → tag or 2 meat')],
  gagarin_deep_space_expanding_the_horizon: [cue('Remote access +1₡')],
  titan_transnational_investing_in_your_future: [cue('Score → agenda counter')],
  whizzard_master_gamer: [cue('3₡ for trashing cards')],
  andromeda_dispossessed_ristie: [cue('9-card opening hand')],
  noise_hacker_extraordinaire: [cue('Install virus → mill R&D')],
  gabriel_santiago_consummate_professional: [cue('First HQ success +2₡')],
  kate_mac_mccaffrey_digital_tinker: [cue('First program or hardware −1₡')],
  chaos_theory_wunderkind: [cue('Memory +1')],
  a_teia_ip_recovery: [
    cue('Install in both remotes', 'Install in a second remote for free'),
  ],
  ampere_cybernetics_for_anyone: [
    cue('Mix factions, 1 copy each', 'One copy per card. Mix agenda factions'),
  ],
  arissana_rocha_nahu_street_artist: [
    cue(
      'Install a program mid-run',
      'Install mid-run. Only trojans stay',
      {
        owner: 'Use during a run. Only trojans stay',
        ownerShort: 'Only trojans stay',
      },
    ),
  ],
  au_co_the_gold_standard_in_clones: [
    cue('Spend 2 power for cards', 'Spend 2 power to keep 2 of R&D’s top 3'),
  ],
  az_mccaffrey_mechanical_prodigy: [
    cue('Save 1₡ on jobs or gear', 'First job, connection or gear costs 1₡ less'),
  ],
  bangun_when_disaster_strikes: [
    cue('Faceup agendas give tags', 'Faceup agenda? Take 2 meat and a tag'),
  ],
  barry_baz_wong_tri_maf_veteran: [
    cue('Install when ice is rezzed', 'Ice rezzed? Install hardware or a resource'),
  ],
  captain_padma_isbister_intrepid_explorer: [
    cue('Run R&D to charge a card', 'Charge a card on your first R&D run'),
  ],
  dewi_subrotoputri_pedagogical_dhalang: [
    cue('Full memory? Run for 1₡', 'Full memory? Succeed to flip for 1₡'),
    cue('Free memory? Run to draw', 'Free memory? Succeed to flip and draw 1'),
  ],
  earth_station_sea_headquarters: [
    cue(
      'HQ runs cost 1₡ more',
      'Only 1 remote. Running HQ costs 1₡ extra',
      {
        owner: 'HQ runs cost 1₡ more. Flip to tax remotes',
        ownerShort: 'HQ runs cost 1₡ more',
      },
    ),
    cue(
      'Remote runs cost +6₡',
      'Remote runs cost 6₡ more. Run HQ to flip',
      {
        owner: 'Only 1 remote. Running it costs 6₡ extra',
        ownerShort: 'Remote runs cost +6₡',
        passiveRow: 'HQ success flips back',
      },
    ),
  ],
  editorial_division_ad_nihilum: [
    cue('Bad pub? Search R&D', 'First bad publicity this turn? Search R&D'),
  ],
  epiphany_analytica_nations_undivided: [
    cue(
      'Spend power to install',
      'Spend power to install from R&D’s top 3',
      {
        owner: 'Steals and trashes power your install',
        ownerShort: 'Steal or trash? Add power',
      },
    ),
  ],
  esa_afontov_eco_insurrectionist: [
    cue('Core damage? Draw 1', 'Core damage? Draw 1 and sabotage 2'),
  ],
  gamenet_where_dreams_are_real: [
    cue('Run fees earn the Corp 1₡', 'Run fees from Corp cards earn 1₡'),
  ],
  haas_bioroid_precision_design: [
    cue('Score to recover a card', 'Hold 1 more. Score to take from Archives'),
  ],
  hiram_0mission_svensson_shadow_of_the_past: [
    cue('New gear? Check R&D', 'Install or trash hardware to peek at R&D'),
  ],
  hoshiko_shiro_untold_protagonist: [
    cue('Access a card to earn 2₡', 'Access a card to gain 2₡ and flip'),
    cue('Draw 1, then lose 1₡', 'Draw 1, lose 1₡. No access flips you back'),
  ],
  hyoubu_institute_absolute_clarity: [
    cue(
      'The first reveal earns 1₡',
      'Your first reveal each turn earns 1₡',
      {
        owner: 'Reveal from grip or stack. First pays 1₡',
        ownerShort: 'The first reveal earns 1₡',
      },
    ),
  ],
  issuaq_adaptics_sustaining_diversity: [
    cue('Lower your score target', 'Delay scoring to lower your goal by 1'),
  ],
  jinteki_restoring_humanity: [
    cue('Facedown in Archives → 1₡', 'A facedown card in Archives pays 1₡'),
  ],
  lat_ethical_freelancer: [
    cue('Equal hands? Draw a card', 'End with hands the same size to draw 1'),
  ],
  leo_construction_labor_solutions: [
    cue(
      'A bioroid can end a run',
      'Trash a rezzed bioroid to end the run',
      {
        owner: 'Use a rezzed bioroid at the run’s server',
        ownerShort: 'Use a rezzed bioroid',
      },
    ),
  ],
  magdalene_keino_chemutai_cryptarchitect: [
    cue('Install 1 card you discard', 'Discard to hand size, then install 1'),
  ],
  melies_u_only_the_brightest: [
    cue('Choose a secret central', 'Pick a secret central. Central runs flip it'),
    campus('HQ'),
    campus('R&D'),
    campus('Archives'),
  ],
  mercury_chrome_libertador: [
    cue('No breaks? Access 1 more', 'No breaks? Access 1 more in HQ or R&D'),
  ],
  mirrormorph_endless_iteration: [
    cue('Vary your first 3 actions', 'Vary your first 3 actions for 1₡ or a fourth'),
  ],
  muslihat_multifarious_marketeer: [
    cue('Peek at your top card', 'Check for a breaker or run event at start'),
  ],
  nbn_reality_plus: [
    cue('Tag to earn 2₡ or draw 2', 'First tag each turn? Gain 2₡ or draw 2'),
  ],
  nebula_talent_management_making_stars: [
    cue('Play an operation to flip', 'Play an operation to gain 1₡ and flip'),
    cue('First operation +1 click', 'Your first operation earns a click'),
  ],
  nova_initiumia_catalyst_impetus: [
    cue('1 copy of each card', 'Your deck can have 1 copy of each card'),
  ],
  nuvem_sa_law_of_the_land: [
    cue('Trash from R&D for 2₡', 'First trash from R&D this turn earns 2₡'),
  ],
  nyusha_sable_sintashta_symphonic_prodigy: [
    cue('Run your mark for a click', 'Succeed on your mark to earn a click'),
  ],
  ob_superheavy_logistics_extract_export_excel: [
    cue('Replace a trashed card', 'Replace a trashed rezzed card for free'),
  ],
  poetri_luxury_brands_all_the_rage: [
    cue('Score to install from R&D', 'Score? Install from R&D. Steal? From HQ'),
  ],
  pravdivost_consulting_political_solutions: [
    cue('Run succeeds? Advance', 'Advance on the first successful run'),
  ],
  pt_untaian_lifes_building_blocks: [
    cue('Up to 3 in HQ? Advance', '3 or fewer in HQ? Advance for 1₡'),
  ],
  rene_loup_arcemont_party_animal: [
    cue('Trash on access to draw 1', 'Trash on access to gain 1₡ and draw 1'),
  ],
  ryo_phoenix_ono_out_of_the_ashes: [
    cue('Sub fired? Succeed for 1₡', 'Succeed after a sub fires to earn 1₡'),
  ],
  sebastiao_souza_pessoa_activist_organizer: [
    cue('Get tagged, install for less', 'Newly tagged? Save 2₡ on a connection'),
  ],
  synapse_global_faster_than_thought: [
    cue(
      'Clear a tag to install free',
      'Remove a tag to install free from HQ',
      {
        owner: 'First tag removed? Install free from HQ',
        ownerShort: 'Clear a tag to install free',
      },
    ),
  ],
  tao_salonga_telepresence_magician: [
    cue('Score or steal? Swap ice', 'Swap ice after a score or steal'),
  ],
  the_catalyst_convention_breaker: [cue('No special ability', 'This starter identity has no special ability')],
  the_syndicate_profit_over_principle: [cue('No special ability', 'This starter identity has no special ability')],
  the_zwicky_group_invisible_hands: [
    cue('Agenda income? Draw 1', 'Agenda or operation pays credits? Draw 1'),
  ],
  thule_subsea_safety_below: [
    cue('Steal? Pay or take 1 core', 'Steal? Take 1 core or pay 1 click and 2₡'),
  ],
  thunderbolt_armaments_peace_through_power: [
    cue('Rez mid-run to boost ice', 'Boost AP or destroyer ice rezzed mid-run'),
  ],
  topan_ormas_leader: [
    cue(
      'Save 2₡, take 1 meat',
      'Save 2₡, then take 1 meat damage',
      {
        owner: 'Once per turn, save 2₡ on the install',
        ownerShort: 'Save 2₡ on this install',
      },
    ),
  ],
  virtual_intelligence_p_i_you_can_call_me_vic: [
    cue(
      'Draw 1 and clear a tag',
      'Draw 1 and remove a tag once per turn',
      { owner: 'Once per turn, even if you have no tags', ownerShort: 'Use once per turn' },
    ),
  ],
  weyland_consortium_built_to_last: [
    cue('Gain 2₡ advancing from 0', 'Advance a card from 0 to 1 to earn 2₡'),
  ],
  zahya_sadeghi_versatile_smuggler: [
    cue('HQ/R&D pays 1₡ per card', 'Earn 1₡ per card accessed in HQ or R&D'),
  ],
}

reminders.reboot_jinteki_biotech_life_imagined = [
  ...reminders.jinteki_biotech_life_imagined.slice(0, 3), facility('+5 advancement counters'),
]

export function identityReminder({ id, face = 0 }: Pick<Face, 'id' | 'face'>): Reminder | undefined {
  return id ? (reminders[id] ?? reminders[baseDesign(id)])?.[face] : undefined
}
